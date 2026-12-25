//! SlimeNRF USB HID receiver discovery and temperature packet decoding (Linux hidraw & Windows Win32 HID).

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use hidapi::HidApi;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::masking::{mask_hid_path, mask_serial};

pub const SLIME_VID: u16 = 0x1209;
pub const SLIME_PID: u16 = 0x7690;
pub const SLIME_MAIN_USAGE_PAGE: u16 = 0x0001;
pub const REPORT_SIZE: usize = 64;
const HIDAPI_READ_BUFFER_SIZE: usize = REPORT_SIZE + 1;
pub const NORMAL_PACKET_SIZE: usize = 16;

/// Errors raised when enumerating, selecting, or reading a SlimeNRF HID receiver.
#[derive(Debug, Error)]
#[error("SlimeNRF HID error: {0}")]
pub struct HidError(pub String);

/// Metadata for a discovered SlimeNRF USB HID receiver.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HidDeviceInfo {
    pub index: usize,
    #[serde(default, skip_serializing)]
    pub path: String,
    pub masked_path: String,
    pub interface_number: i32,
    pub usage_page: u16,
    pub usage: u16,
    pub product: String,
    #[serde(default, skip_serializing)]
    pub serial: String,
    pub masked_serial: String,
}

/// Optional criteria used when more than one SlimeNRF receiver is connected.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HidSelector {
    pub device_index: Option<usize>,
    pub serial: Option<String>,
    pub path: Option<String>,
}

/// One decoded temperature packet received from a tracker over HID.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempSample {
    pub tracker_id: u8,
    pub temp_c: f64,
    pub packet_type: u8,
    pub rssi: u8,
    pub raw_temp: u8,
    pub received_at: Instant,
}

/// Boundary trait allowing real HID hardware, deterministic physics simulations, and unit tests to share one runner.
pub trait TemperatureSource: Send {
    fn read_samples(&mut self, timeout: Duration) -> Result<Vec<TempSample>, HidError>;
}

/// Decodes a SlimeNRF normal-packet temperature byte (0.5 C quantization centered at 25.0 C).
#[must_use]
pub fn decode_normal_temp(raw_temp: u8) -> Option<f64> {
    if raw_temp == 0 {
        return None;
    }
    Some((f64::from(raw_temp) - 128.0) / 2.0 + 25.0)
}

/// Normalizes a raw HIDAPI input buffer (64 bytes on Linux or 65 bytes with leading 0x00 report ID on Windows).
pub fn normalize_input_report(raw: &[u8]) -> Result<&[u8], HidError> {
    if raw.is_empty() {
        return Ok(&[]);
    }
    if raw.len() <= REPORT_SIZE {
        return Ok(raw);
    }
    if raw.len() == HIDAPI_READ_BUFFER_SIZE && raw[0] == 0 {
        return Ok(&raw[1..]);
    }
    Err(HidError(format!(
        "unexpected HID input report length {}",
        raw.len()
    )))
}

/// Parses one 64-byte SlimeNRF HID report into zero or more tracker temperature samples.
#[must_use]
pub fn parse_normal_report(report: &[u8], received_at: Instant) -> Vec<TempSample> {
    let mut samples = Vec::new();
    for chunk in report.as_chunks::<NORMAL_PACKET_SIZE>().0 {
        if chunk.iter().all(|&b| b == 0) {
            continue;
        }
        let packet_type = chunk[0];
        if packet_type != 0 && packet_type != 2 {
            continue;
        }
        let Some(temp_c) = decode_normal_temp(chunk[4]) else {
            continue;
        };
        samples.push(TempSample {
            tracker_id: chunk[1],
            temp_c,
            packet_type,
            rssi: chunk[15],
            raw_temp: chunk[4],
            received_at,
        });
    }
    samples
}

fn is_vendor_usage_page(usage_page: u16) -> bool {
    usage_page != 0 && usage_page != SLIME_MAIN_USAGE_PAGE
}

fn normalized_serial_key(serial: &str) -> String {
    serial.trim().to_ascii_uppercase()
}

fn single_main_candidate<'a>(candidates: &[&'a HidDeviceInfo]) -> Option<&'a HidDeviceInfo> {
    let mut has_unserialized_main = false;
    let mut serials_with_usage_page = HashSet::new();
    for device in candidates {
        let serial_key = normalized_serial_key(&device.serial);
        if device.usage_page == SLIME_MAIN_USAGE_PAGE && serial_key.is_empty() {
            has_unserialized_main = true;
        }
        if device.usage_page != 0 && !serial_key.is_empty() {
            serials_with_usage_page.insert(serial_key);
        }
    }

    let mut matched = candidates.iter().copied().filter(|device| {
        if device.usage_page == SLIME_MAIN_USAGE_PAGE {
            return true;
        }
        if device.usage_page != 0 {
            return false;
        }
        let serial_key = normalized_serial_key(&device.serial);
        if serial_key.is_empty() {
            !has_unserialized_main
        } else {
            !serials_with_usage_page.contains(&serial_key)
        }
    });
    let first = matched.next()?;
    matched.next().is_none().then_some(first)
}

/// Filters raw `1209:7690` HID interfaces down to the main tracker interface per receiver.
///
/// Excludes non-zero vendor usage pages like `0xFF00` data collect and `0xFF01` console,
/// deduplicates paths, and falls back to the lowest `interface_number` among `usage_page == 0`
/// interfaces only when no sibling with the same non-empty serial reports a non-zero `usage_page`,
/// or when no unserialized sibling reports `usage_page == 0x0001`.
#[must_use]
pub fn filter_slime_hid_interfaces(candidates: Vec<HidDeviceInfo>) -> Vec<HidDeviceInfo> {
    let mut excluded_paths = HashSet::new();
    let mut serials_with_usage_page = HashSet::new();
    let mut path_to_slot: HashMap<String, usize> = HashMap::new();
    let mut deduped: Vec<HidDeviceInfo> = Vec::with_capacity(candidates.len());

    for device in candidates {
        if device.usage_page != 0 {
            let serial_key = normalized_serial_key(&device.serial);
            if !serial_key.is_empty() {
                serials_with_usage_page.insert(serial_key);
            }
        }
        if is_vendor_usage_page(device.usage_page) {
            excluded_paths.insert(device.path);
            continue;
        }
        if let Some(&slot) = path_to_slot.get(&device.path) {
            let existing = &mut deduped[slot];
            if existing.usage_page == 0 && device.usage_page == SLIME_MAIN_USAGE_PAGE {
                existing.usage_page = device.usage_page;
                existing.usage = device.usage;
                if existing.interface_number < 0 && device.interface_number >= 0 {
                    existing.interface_number = device.interface_number;
                }
            }
            if existing.serial.trim().is_empty() && !device.serial.trim().is_empty() {
                existing.serial = device.serial;
                existing.masked_serial = device.masked_serial;
                existing.masked_path = device.masked_path;
            }
        } else {
            path_to_slot.insert(device.path.clone(), deduped.len());
            deduped.push(device);
        }
    }
    deduped.retain(|device| {
        if excluded_paths.contains(&device.path) {
            let serial_key = normalized_serial_key(&device.serial);
            if !serial_key.is_empty() {
                serials_with_usage_page.insert(serial_key);
            }
            false
        } else {
            true
        }
    });

    let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
    for (slot, device) in deduped.iter().enumerate() {
        groups
            .entry(normalized_serial_key(&device.serial))
            .or_default()
            .push(slot);
    }

    let mut keep = vec![false; deduped.len()];
    for (serial_key, slots) in groups {
        let has_main = slots
            .iter()
            .any(|&slot| deduped[slot].usage_page == SLIME_MAIN_USAGE_PAGE);
        if has_main {
            for slot in slots {
                if deduped[slot].usage_page == SLIME_MAIN_USAGE_PAGE {
                    keep[slot] = true;
                }
            }
            continue;
        }

        if !serial_key.is_empty() && serials_with_usage_page.contains(&serial_key) {
            continue;
        }

        let min_iface = slots
            .iter()
            .map(|&slot| deduped[slot].interface_number)
            .filter(|&iface| iface >= 0)
            .min();
        let eligible: Vec<usize> = slots
            .into_iter()
            .filter(|&slot| min_iface.is_none_or(|min| deduped[slot].interface_number == min))
            .collect();

        if serial_key.is_empty() {
            for slot in eligible {
                keep[slot] = true;
            }
        } else if let Some(winner) = eligible.into_iter().min_by(|&a, &b| {
            deduped[a]
                .path
                .cmp(&deduped[b].path)
                .then_with(|| a.cmp(&b))
        }) {
            keep[winner] = true;
        }
    }

    let mut filtered = Vec::with_capacity(deduped.len());
    for (mut device, is_kept) in deduped.into_iter().zip(keep) {
        if is_kept {
            device.index = filtered.len();
            filtered.push(device);
        }
    }
    filtered
}

/// Enumerates connected SlimeNRF USB HID receivers (VID:PID `1209:7690`).
pub fn enumerate_slime_hid() -> Result<Vec<HidDeviceInfo>, HidError> {
    let api =
        HidApi::new().map_err(|err| HidError(format!("failed to initialize HIDAPI: {err}")))?;
    let mut candidates = Vec::new();
    for info in api.device_list() {
        if info.vendor_id() != SLIME_VID || info.product_id() != SLIME_PID {
            continue;
        }
        let path = info.path().to_string_lossy().into_owned();
        let serial = info.serial_number().unwrap_or_default().to_owned();
        let product = info
            .product_string()
            .unwrap_or("SlimeNRF Receiver")
            .to_owned();
        candidates.push(HidDeviceInfo {
            index: candidates.len(),
            masked_path: mask_hid_path(&path, &serial),
            masked_serial: mask_serial(&serial),
            path,
            interface_number: info.interface_number(),
            usage_page: info.usage_page(),
            usage: info.usage(),
            product,
            serial,
        });
    }
    Ok(filter_slime_hid_interfaces(candidates))
}

/// Selects one receiver matching `selector`, or the sole receiver when none is specified.
pub fn select_slime_hid<'a>(
    devices: &'a [HidDeviceInfo],
    selector: &HidSelector,
) -> Result<&'a HidDeviceInfo, HidError> {
    if devices.is_empty() {
        return Err(HidError(
            "no SlimeNRF USB HID receiver (VID:PID 1209:7690) was found".to_owned(),
        ));
    }
    if let Some(index) = selector.device_index {
        return devices.get(index).ok_or_else(|| {
            HidError(format!(
                "receiver index {index} is out of range 0..{}",
                devices.len() - 1
            ))
        });
    }
    if let Some(serial) = selector.serial.as_deref().filter(|s| !s.trim().is_empty()) {
        let matches: Vec<&HidDeviceInfo> = devices
            .iter()
            .filter(|d| d.serial.eq_ignore_ascii_case(serial.trim()))
            .collect();
        return match matches.as_slice() {
            [only] => Ok(*only),
            [] => Err(HidError(
                "no receiver matched the requested serial".to_owned(),
            )),
            _ => single_main_candidate(&matches).ok_or_else(|| {
                HidError(format!(
                    "serial selector matched {} receivers",
                    matches.len()
                ))
            }),
        };
    }
    if let Some(path) = selector.path.as_deref().filter(|s| !s.trim().is_empty()) {
        let matches: Vec<&HidDeviceInfo> =
            devices.iter().filter(|d| d.path == path.trim()).collect();
        return match matches.as_slice() {
            [only] => Ok(*only),
            [] => Err(HidError(
                "no receiver matched the requested HID path".to_owned(),
            )),
            _ => Err(HidError(format!(
                "path selector matched {} receivers",
                matches.len()
            ))),
        };
    }
    if devices.len() == 1 {
        return Ok(&devices[0]);
    }
    let all: Vec<&HidDeviceInfo> = devices.iter().collect();
    if let Some(only) = single_main_candidate(&all) {
        return Ok(only);
    }
    Err(HidError(
        "multiple receivers found; select a receiver by index, serial, or path".to_owned(),
    ))
}

/// Formats a safe, secret-masked log line describing a discovered HID receiver.
#[must_use]
pub fn format_hid_log(info: &HidDeviceInfo) -> String {
    format!(
        "HID [{}] iface={} path='{}' product='{}' serial='{}'",
        info.index, info.interface_number, info.masked_path, info.product, info.masked_serial
    )
}

/// Live hardware HID receiver handle.
pub struct SlimeHidReader {
    info: HidDeviceInfo,
    device: hidapi::HidDevice,
    buf: [u8; HIDAPI_READ_BUFFER_SIZE],
}

impl std::fmt::Debug for SlimeHidReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SlimeHidReader")
            .field("info", &self.info.masked_serial)
            .finish_non_exhaustive()
    }
}

impl SlimeHidReader {
    /// Discovers and opens the matching SlimeNRF HID receiver.
    pub fn open(selector: &HidSelector) -> Result<(Self, Vec<HidDeviceInfo>), HidError> {
        let api =
            HidApi::new().map_err(|err| HidError(format!("failed to initialize HIDAPI: {err}")))?;
        let devices = enumerate_slime_hid()?;
        let selected = select_slime_hid(&devices, selector)?.clone();
        let c_path = std::ffi::CString::new(selected.path.as_str())
            .map_err(|_| HidError("invalid HID device path".to_owned()))?;
        let device = api.open_path(c_path.as_c_str()).map_err(|err| {
            #[cfg(target_os = "linux")]
            let hint = "permission denied or busy; install udev rule for 1209:7690 or close other apps using the receiver";
            #[cfg(windows)]
            let hint = "device busy or access denied; close SlimeVR Server or other apps reading the receiver";
            #[cfg(not(any(target_os = "linux", windows)))]
            let hint = "permission denied or device busy";
            HidError(format!("{hint} ({err})"))
        })?;
        Ok((
            Self {
                info: selected,
                device,
                buf: [0; HIDAPI_READ_BUFFER_SIZE],
            },
            devices,
        ))
    }
}

impl TemperatureSource for SlimeHidReader {
    fn read_samples(&mut self, timeout: Duration) -> Result<Vec<TempSample>, HidError> {
        let timeout_ms = i32::try_from(timeout.as_millis()).unwrap_or(500);
        let n = self
            .device
            .read_timeout(&mut self.buf, timeout_ms)
            .map_err(|err| HidError(format!("HID read failed: {err}")))?;
        if n == 0 {
            return Ok(Vec::new());
        }
        let payload = normalize_input_report(&self.buf[..n])?;
        Ok(parse_normal_report(payload, Instant::now()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_zero_as_none_and_half_degree_steps() {
        assert_eq!(decode_normal_temp(0), None);
        assert_eq!(decode_normal_temp(128), Some(25.0));
        assert_eq!(decode_normal_temp(160), Some(41.0));
        assert_eq!(decode_normal_temp(161), Some(41.5));
    }

    #[test]
    fn parses_linux_64b_and_windows_65b_reports() {
        let mut raw = [0u8; 65];
        // Leading Windows HIDAPI report ID 0x00, followed by 2 valid 16-byte tracker packets.
        raw[1] = 0;
        raw[2] = 7;
        raw[5] = 160;
        raw[16] = 202;
        raw[17] = 2;
        raw[18] = 8;
        raw[21] = 164;
        raw[32] = 199;

        let normalized = normalize_input_report(&raw).expect("normalize 65b");
        assert_eq!(normalized.len(), 64);
        let now = Instant::now();
        let samples = parse_normal_report(normalized, now);
        assert_eq!(samples.len(), 2);
        assert_eq!(
            (samples[0].tracker_id, samples[0].temp_c, samples[0].rssi),
            (7, 41.0, 202)
        );
        assert_eq!(
            (samples[1].tracker_id, samples[1].temp_c, samples[1].rssi),
            (8, 43.0, 199)
        );

        let linux_samples = parse_normal_report(&raw[1..], now);
        assert_eq!(linux_samples.len(), 2);
    }

    #[test]
    fn format_hid_log_masks_serial() {
        let serial = "RECEIVERSECRET123";
        let info = HidDeviceInfo {
            index: 0,
            path: format!("hid://{serial}"),
            masked_path: mask_hid_path(&format!("hid://{serial}"), serial),
            interface_number: 0,
            usage_page: 1,
            usage: 2,
            product: "SlimeNRF".to_owned(),
            serial: serial.to_owned(),
            masked_serial: mask_serial(serial),
        };
        let line = format_hid_log(&info);
        assert!(!line.contains(serial));
        assert!(line.contains("RECE...T123"));
    }

    #[test]
    fn prefers_standard_generic_desktop_interface_over_vendor_data_collect() {
        let devices = vec![
            HidDeviceInfo {
                index: 0,
                path: "/dev/hidraw0".to_owned(),
                masked_path: "/dev/hidraw0".to_owned(),
                interface_number: 1,
                usage_page: 0xFF00,
                usage: 1,
                product: "SlimeNRF DataCollect".to_owned(),
                serial: "ABC123".to_owned(),
                masked_serial: "ABC1...C123".to_owned(),
            },
            HidDeviceInfo {
                index: 1,
                path: "/dev/hidraw1".to_owned(),
                masked_path: "/dev/hidraw1".to_owned(),
                interface_number: 0,
                usage_page: 0x0001,
                usage: 2,
                product: "SlimeNRF Receiver".to_owned(),
                serial: "ABC123".to_owned(),
                masked_serial: "ABC1...C123".to_owned(),
            },
        ];
        let picked = select_slime_hid(&devices, &HidSelector::default()).expect("pick standard");
        assert_eq!(picked.index, 1);
        assert_eq!(picked.usage_page, 0x0001);

        let by_serial = select_slime_hid(
            &devices,
            &HidSelector {
                serial: Some("ABC123".to_owned()),
                ..Default::default()
            },
        )
        .expect("pick standard by serial");
        assert_eq!(by_serial.index, 1);

        let json = serde_json::to_string(&devices[1]).expect("json");
        assert!(!json.contains("ABC123"));
        assert!(!json.contains("/dev/hidraw1") || json.contains("maskedPath"));
    }

    fn fake_hid_device(
        index: usize,
        path: &str,
        serial: &str,
        interface_number: i32,
        usage_page: u16,
    ) -> HidDeviceInfo {
        HidDeviceInfo {
            index,
            masked_path: mask_hid_path(path, serial),
            masked_serial: mask_serial(serial),
            path: path.to_owned(),
            interface_number,
            usage_page,
            usage: if usage_page == SLIME_MAIN_USAGE_PAGE {
                2
            } else {
                1
            },
            product: "SlimeNRF Receiver".to_owned(),
            serial: serial.to_owned(),
        }
    }

    #[test]
    fn filters_single_receiver_with_main_data_collect_and_console_interfaces() {
        let candidates = vec![
            fake_hid_device(0, "/dev/hidraw0", "RCV-A", 2, 0xFF01),
            fake_hid_device(1, "/dev/hidraw1", "RCV-A", 1, 0xFF00),
            fake_hid_device(2, "/dev/hidraw2", "RCV-A", 0, 0x0001),
        ];

        let filtered = filter_slime_hid_interfaces(candidates);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].index, 0);
        assert_eq!(filtered[0].path, "/dev/hidraw2");
        assert_eq!(filtered[0].interface_number, 0);
        assert_eq!(filtered[0].usage_page, 0x0001);

        let selected = select_slime_hid(&filtered, &HidSelector::default()).expect("sole main");
        assert_eq!(selected.path, "/dev/hidraw2");
    }

    #[test]
    fn filters_multiple_receivers_with_vendor_siblings_and_preserves_selection() {
        let candidates = vec![
            fake_hid_device(0, "/dev/hidraw0", "RCV-A", 2, 0xFF01),
            fake_hid_device(1, "/dev/hidraw1", "RCV-A", 0, 0x0001),
            fake_hid_device(2, "/dev/hidraw2", "RCV-A", 1, 0xFF00),
            fake_hid_device(3, "/dev/hidraw3", "RCV-B", 1, 0xFF00),
            fake_hid_device(4, "/dev/hidraw4", "RCV-B", 2, 0xFF01),
            fake_hid_device(5, "/dev/hidraw5", "RCV-B", 0, 0x0001),
        ];

        let filtered = filter_slime_hid_interfaces(candidates);
        assert_eq!(filtered.len(), 2);
        assert_eq!(
            (
                filtered[0].index,
                filtered[0].serial.as_str(),
                filtered[0].path.as_str()
            ),
            (0, "RCV-A", "/dev/hidraw1")
        );
        assert_eq!(
            (
                filtered[1].index,
                filtered[1].serial.as_str(),
                filtered[1].path.as_str()
            ),
            (1, "RCV-B", "/dev/hidraw5")
        );

        assert!(select_slime_hid(&filtered, &HidSelector::default()).is_err());

        let by_index = select_slime_hid(
            &filtered,
            &HidSelector {
                device_index: Some(1),
                ..Default::default()
            },
        )
        .expect("select second receiver by index");
        assert_eq!(by_index.path, "/dev/hidraw5");

        let by_serial = select_slime_hid(
            &filtered,
            &HidSelector {
                serial: Some("rcv-b".to_owned()),
                ..Default::default()
            },
        )
        .expect("select second receiver by serial");
        assert_eq!(by_serial.path, "/dev/hidraw5");
    }

    #[test]
    fn drops_zero_usage_page_sibling_when_same_serial_has_main_interface() {
        let candidates = vec![
            fake_hid_device(0, "/dev/hidraw0", "RCV-A", 1, 0x0000),
            fake_hid_device(1, "/dev/hidraw0", "RCV-A", 1, 0xFF00),
            fake_hid_device(2, "/dev/hidraw1", "RCV-A", 2, 0x0000),
            fake_hid_device(3, "/dev/hidraw2", "rcv-a", 0, 0x0000),
            fake_hid_device(4, "/dev/hidraw2", "RCV-A", 0, 0x0001),
            fake_hid_device(5, "/dev/hidraw3", "RCV-A", 2, 0xFF01),
        ];

        let filtered = filter_slime_hid_interfaces(candidates);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].index, 0);
        assert_eq!(filtered[0].path, "/dev/hidraw2");
        assert_eq!(filtered[0].usage_page, 0x0001);
    }

    #[test]
    fn falls_back_to_lowest_interface_number_when_all_usage_pages_are_zero() {
        let single_candidates = vec![
            fake_hid_device(0, "/dev/hidraw0", "ZERO-A", 2, 0x0000),
            fake_hid_device(1, "/dev/hidraw1", "ZERO-A", 0, 0x0000),
            fake_hid_device(2, "/dev/hidraw2", "ZERO-A", 1, 0x0000),
        ];
        let single = filter_slime_hid_interfaces(single_candidates);
        assert_eq!(single.len(), 1);
        assert_eq!(single[0].index, 0);
        assert_eq!(single[0].path, "/dev/hidraw1");
        assert_eq!(single[0].interface_number, 0);

        let multi_candidates = vec![
            fake_hid_device(0, "/dev/hidraw0", "ZERO-A", 1, 0x0000),
            fake_hid_device(1, "/dev/hidraw1", "ZERO-A", 0, 0x0000),
            fake_hid_device(2, "/dev/hidraw2", "ZERO-B", -1, 0x0000),
            fake_hid_device(3, "/dev/hidraw3", "ZERO-B", 2, 0x0000),
            fake_hid_device(4, "/dev/hidraw4", "ZERO-B", 0, 0x0000),
        ];
        let multi = filter_slime_hid_interfaces(multi_candidates);
        assert_eq!(multi.len(), 2);
        assert_eq!(
            (
                multi[0].index,
                multi[0].serial.as_str(),
                multi[0].path.as_str(),
                multi[0].interface_number
            ),
            (0, "ZERO-A", "/dev/hidraw1", 0)
        );
        assert_eq!(
            (
                multi[1].index,
                multi[1].serial.as_str(),
                multi[1].path.as_str(),
                multi[1].interface_number
            ),
            (1, "ZERO-B", "/dev/hidraw4", 0)
        );

        let unserialized_candidates = vec![
            fake_hid_device(0, "/dev/hidraw0", "", 0, 0x0000),
            fake_hid_device(1, "/dev/hidraw1", "", 1, 0x0000),
            fake_hid_device(2, "/dev/hidraw2", "", 0, 0x0000),
            fake_hid_device(3, "/dev/hidraw3", "", 2, 0x0000),
        ];
        let unserialized = filter_slime_hid_interfaces(unserialized_candidates);
        assert_eq!(unserialized.len(), 2);
        assert_eq!(unserialized[0].path, "/dev/hidraw0");
        assert_eq!(unserialized[1].path, "/dev/hidraw2");
    }

    #[test]
    fn excludes_vendor_only_interfaces_and_keeps_mixed_receivers_distinct() {
        let vendor_only = filter_slime_hid_interfaces(vec![
            fake_hid_device(0, "/dev/hidraw0", "RCV-V", 1, 0xFF00),
            fake_hid_device(1, "/dev/hidraw1", "RCV-V", 2, 0xFF01),
        ]);
        assert!(vendor_only.is_empty());
        assert!(select_slime_hid(&vendor_only, &HidSelector::default()).is_err());

        let mixed = filter_slime_hid_interfaces(vec![
            fake_hid_device(0, "/dev/hidraw0", "RCV-MAIN", 0, 0x0001),
            fake_hid_device(1, "/dev/hidraw1", "RCV-MAIN", 2, 0xFF01),
            fake_hid_device(2, "/dev/hidraw2", "RCV-ZERO", 1, 0x0000),
            fake_hid_device(3, "/dev/hidraw3", "RCV-ZERO", 0, 0x0000),
        ]);
        assert_eq!(mixed.len(), 2);
        assert_eq!(mixed[0].path, "/dev/hidraw0");
        assert_eq!(mixed[1].path, "/dev/hidraw3");
        assert!(select_slime_hid(&mixed, &HidSelector::default()).is_err());

        let selected = select_slime_hid(
            &mixed,
            &HidSelector {
                serial: Some("RCV-ZERO".to_owned()),
                ..Default::default()
            },
        )
        .expect("select zero-fallback receiver by serial");
        assert_eq!(selected.path, "/dev/hidraw3");
    }

    #[test]
    fn rejects_zero_usage_page_sibling_when_serial_reports_vendor_usage_page() {
        let console_and_untyped = vec![
            fake_hid_device(0, "/dev/hidraw0", "RCV-CONSOLE", 2, 0xFF01),
            fake_hid_device(1, "/dev/hidraw1", "RCV-CONSOLE", 0, 0x0000),
        ];
        assert!(select_slime_hid(&console_and_untyped, &HidSelector::default()).is_err());
        let filtered = filter_slime_hid_interfaces(console_and_untyped);
        assert!(filtered.is_empty());
        assert!(select_slime_hid(&filtered, &HidSelector::default()).is_err());

        let data_and_untyped = vec![
            fake_hid_device(0, "/dev/hidraw0", "rcv-data", 1, 0xFF00),
            fake_hid_device(1, "/dev/hidraw1", " RCV-DATA ", 0, 0x0000),
            fake_hid_device(2, "/dev/hidraw2", "RCV-ZERO", 1, 0x0000),
            fake_hid_device(3, "/dev/hidraw3", "RCV-ZERO", 0, 0x0000),
        ];
        let filtered_mixed = filter_slime_hid_interfaces(data_and_untyped);
        assert_eq!(filtered_mixed.len(), 1);
        assert_eq!(filtered_mixed[0].index, 0);
        assert_eq!(filtered_mixed[0].serial, "RCV-ZERO");
        assert_eq!(filtered_mixed[0].path, "/dev/hidraw3");
    }

    #[test]
    fn does_not_poison_unserialized_zero_usage_page_device_from_empty_serial_vendor_path() {
        let candidates = vec![
            fake_hid_device(0, "/dev/hidraw0", "", 2, 0xFF01),
            fake_hid_device(1, "/dev/hidraw1", "", 0, 0x0000),
        ];
        let filtered = filter_slime_hid_interfaces(candidates);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].index, 0);
        assert_eq!(filtered[0].path, "/dev/hidraw1");
        assert_eq!(filtered[0].usage_page, 0x0000);

        let selected =
            select_slime_hid(&filtered, &HidSelector::default()).expect("unserialized fallback");
        assert_eq!(selected.path, "/dev/hidraw1");

        let with_duplicate_vendor_path_and_whitespace = vec![
            fake_hid_device(0, "/dev/hidraw0", "", 2, 0xFF01),
            fake_hid_device(1, "/dev/hidraw0", "", 2, 0x0000),
            fake_hid_device(2, "/dev/hidraw2", "   ", 1, 0xFF00),
            fake_hid_device(3, "/dev/hidraw1", "", 0, 0x0000),
        ];
        let filtered_extra = filter_slime_hid_interfaces(with_duplicate_vendor_path_and_whitespace);
        assert_eq!(filtered_extra.len(), 1);
        assert_eq!(filtered_extra[0].index, 0);
        assert_eq!(filtered_extra[0].path, "/dev/hidraw1");
        assert_eq!(filtered_extra[0].usage_page, 0x0000);
    }
}

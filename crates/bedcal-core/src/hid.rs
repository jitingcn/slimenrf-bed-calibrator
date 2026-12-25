//! SlimeNRF USB HID receiver discovery and temperature packet decoding (Linux hidraw & Windows Win32 HID).

use std::time::{Duration, Instant};

use hidapi::HidApi;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::masking::{mask_hid_path, mask_serial};

pub const SLIME_VID: u16 = 0x1209;
pub const SLIME_PID: u16 = 0x7690;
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

/// Enumerates connected SlimeNRF USB HID receivers (VID:PID `1209:7690`).
pub fn enumerate_slime_hid() -> Result<Vec<HidDeviceInfo>, HidError> {
    let api =
        HidApi::new().map_err(|err| HidError(format!("failed to initialize HIDAPI: {err}")))?;
    let mut devices = Vec::new();
    for info in api.device_list() {
        if info.vendor_id() != SLIME_VID || info.product_id() != SLIME_PID {
            continue;
        }
        let path = info.path().to_string_lossy().into_owned();
        if devices
            .iter()
            .any(|existing: &HidDeviceInfo| existing.path == path)
        {
            continue;
        }
        let serial = info.serial_number().unwrap_or_default().to_owned();
        let product = info
            .product_string()
            .unwrap_or("SlimeNRF Receiver")
            .to_owned();
        devices.push(HidDeviceInfo {
            index: devices.len(),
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
    Ok(devices)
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
            _ => {
                let standard: Vec<&HidDeviceInfo> = matches
                    .iter()
                    .copied()
                    .filter(|d| d.usage_page == 0x0001)
                    .collect();
                if standard.len() == 1 {
                    Ok(standard[0])
                } else {
                    Err(HidError(format!(
                        "serial selector matched {} receivers",
                        matches.len()
                    )))
                }
            }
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
    // Receiver builds with data-collection expose an extra vendor interface (`usage_page == 0xFF00`).
    // Prefer the standard Generic Desktop HID interface (`usage_page == 0x0001`) when unambiguous.
    let standard: Vec<&HidDeviceInfo> = devices.iter().filter(|d| d.usage_page == 0x0001).collect();
    if standard.len() == 1 {
        return Ok(standard[0]);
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
}

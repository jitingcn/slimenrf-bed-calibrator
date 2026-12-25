//! SlimeNRF USB CDC serial port discovery and acknowledged T-Cal command transmission.

use std::io::{BufRead, BufReader, Write};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serialport::SerialPortType;
use thiserror::Error;

use crate::hid::{SLIME_PID, SLIME_VID};
use crate::masking::mask_serial;

pub const TCAL_AUTO_OFF_COMMAND: &str = "send all tcal auto off";
pub const DEFAULT_RECEIVER_BAUD: u32 = 115_200;
const DFU_TOUCH_BAUD: u32 = 1200;

const ERROR_MARKERS: &[&str] = &[
    "unknown command",
    "unknown tcal",
    "invalid tcal",
    "usage: send <id|all> tcal",
    "not queued: no active trackers",
    "failed: status",
];

const TCAL_AUTO_OFF_ACK_MARKERS: &[&str] = &[
    "t-cal auto-calibration disable request sent",
    "tcal auto-calibration disable request sent",
];

/// Errors raised when enumerating or talking to the receiver CDC console.
#[derive(Debug, Error)]
#[error("receiver serial {port} failed: {reason}")]
pub struct ReceiverSerialError {
    pub port: String,
    pub reason: String,
}

/// Discovered host serial port metadata for UI selection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SerialPortEntry {
    pub port: String,
    pub label: String,
    pub is_slimenrf: bool,
    pub masked_serial: Option<String>,
}

/// Settings for sending the final receiver console command.
#[derive(Debug, Clone, PartialEq)]
pub struct ReceiverSerialSettings {
    pub port: String,
    pub baud: u32,
    pub io_timeout: Duration,
    pub read_window: Duration,
    pub command: String,
    pub dry_run: bool,
}

impl Default for ReceiverSerialSettings {
    fn default() -> Self {
        Self {
            port: String::new(),
            baud: DEFAULT_RECEIVER_BAUD,
            io_timeout: Duration::from_millis(250),
            read_window: Duration::from_secs(2),
            command: TCAL_AUTO_OFF_COMMAND.to_owned(),
            dry_run: false,
        }
    }
}

/// Lists available serial ports, sorting detected SlimeNRF CDC receivers first.
#[must_use]
pub fn enumerate_serial_ports() -> Vec<SerialPortEntry> {
    let Ok(ports) = serialport::available_ports() else {
        return Vec::new();
    };
    let mut entries: Vec<SerialPortEntry> = ports
        .into_iter()
        .map(|info| {
            let (is_slimenrf, product, masked_serial) = match info.port_type {
                SerialPortType::UsbPort(usb) => {
                    let is_slime = usb.vid == SLIME_VID && usb.pid == SLIME_PID;
                    let serial = usb
                        .serial_number
                        .as_deref()
                        .filter(|s| !s.trim().is_empty())
                        .map(mask_serial);
                    (is_slime, usb.product, serial)
                }
                _ => (false, None, None),
            };
            let label = match (is_slimenrf, product.as_deref(), masked_serial.as_deref()) {
                (true, _, Some(s)) => format!("{} · SlimeNRF ({s})", info.port_name),
                (true, _, None) => format!("{} · SlimeNRF Receiver", info.port_name),
                (false, Some(prod), _) if !prod.trim().is_empty() => {
                    format!("{} · {}", info.port_name, prod.trim())
                }
                _ => info.port_name.clone(),
            };
            SerialPortEntry {
                port: info.port_name,
                label,
                is_slimenrf,
                masked_serial,
            }
        })
        .collect();
    entries.sort_by(|a, b| {
        b.is_slimenrf
            .cmp(&a.is_slimenrf)
            .then_with(|| a.port.cmp(&b.port))
    });
    entries
}

/// Resolves an explicit port or auto-selects the sole detected SlimeNRF CDC port.
pub fn resolve_receiver_port(configured: &str) -> Result<String, ReceiverSerialError> {
    let trimmed = configured.trim();
    if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("auto") {
        return Ok(trimmed.to_owned());
    }
    let ports = enumerate_serial_ports();
    let slime_ports: Vec<&SerialPortEntry> = ports.iter().filter(|p| p.is_slimenrf).collect();
    match slime_ports.as_slice() {
        [only] => Ok(only.port.clone()),
        [] => Err(ReceiverSerialError {
            port: "auto".to_owned(),
            reason: "no SlimeNRF USB CDC serial port was detected; select a port manually"
                .to_owned(),
        }),
        _ => Err(ReceiverSerialError {
            port: "auto".to_owned(),
            reason: "multiple SlimeNRF USB CDC serial ports detected; select one explicitly"
                .to_owned(),
        }),
    }
}

/// Sends a receiver console command and validates its response lines for rejection or missing ACK.
pub fn send_receiver_command<F: FnMut(String)>(
    settings: &ReceiverSerialSettings,
    mut on_log: F,
) -> Result<Vec<String>, ReceiverSerialError> {
    let command = settings.command.trim();
    if command.is_empty() {
        return Err(ReceiverSerialError {
            port: settings.port.clone(),
            reason: "command is empty".to_owned(),
        });
    }
    if settings.baud == DFU_TOUCH_BAUD {
        return Err(ReceiverSerialError {
            port: settings.port.clone(),
            reason: "1200 baud is forbidden because it triggers SlimeNRF USB DFU bootloader entry"
                .to_owned(),
        });
    }
    if settings.dry_run {
        let port_label = if settings.port.trim().is_empty() {
            "auto"
        } else {
            settings.port.trim()
        };
        on_log(format!(
            "SERIAL DRY RUN {port_label} @ {}: {command} (not sent)",
            settings.baud
        ));
        return Ok(Vec::new());
    }

    let port_name = resolve_receiver_port(&settings.port)?;
    on_log(format!("SERIAL {port_name} @ {}: {command}", settings.baud));

    let mut port = serialport::new(&port_name, settings.baud)
        .timeout(settings.io_timeout)
        .dtr_on_open(true)
        .open()
        .map_err(|err| ReceiverSerialError {
            port: port_name.clone(),
            reason: err.to_string(),
        })?;
    let _ = port.write_data_terminal_ready(true);
    // Receiver firmware polls USB CDC DTR at 10 ms before starting its console session.
    std::thread::sleep(Duration::from_millis(150));
    let _ = port.clear(serialport::ClearBuffer::Input);

    writeln!(port, "{command}").map_err(|err| ReceiverSerialError {
        port: port_name.clone(),
        reason: err.to_string(),
    })?;
    port.flush().map_err(|err| ReceiverSerialError {
        port: port_name.clone(),
        reason: err.to_string(),
    })?;

    let mut reader = BufReader::new(port);
    let mut lines = Vec::new();
    let deadline = Instant::now() + settings.read_window;
    let mut raw_buf = Vec::<u8>::with_capacity(256);
    while Instant::now() < deadline {
        match reader.read_until(b'\n', &mut raw_buf) {
            Ok(0) => std::thread::sleep(Duration::from_millis(25)),
            Ok(_) => {
                if raw_buf.ends_with(b"\n") {
                    let line = String::from_utf8_lossy(&raw_buf)
                        .trim_end_matches(['\r', '\n'])
                        .to_owned();
                    raw_buf.clear();
                    if !line.is_empty() {
                        on_log(format!("SERIAL <= {line}"));
                        lines.push(line);
                    }
                }
            }
            Err(err)
                if err.kind() == std::io::ErrorKind::TimedOut
                    || err.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(err) => {
                return Err(ReceiverSerialError {
                    port: port_name,
                    reason: err.to_string(),
                });
            }
        }
    }
    if !raw_buf.is_empty() {
        let line = String::from_utf8_lossy(&raw_buf)
            .trim_end_matches(['\r', '\n'])
            .to_owned();
        if !line.is_empty() {
            on_log(format!("SERIAL <= {line}"));
            lines.push(line);
        }
    }
    if lines.is_empty() {
        on_log("SERIAL no response before read timeout".to_owned());
    }
    ensure_receiver_command_accepted(&lines, command, &port_name)?;
    Ok(lines)
}

/// Validates console response lines, rejecting unknown commands and requiring an explicit T-Cal off ACK.
pub fn ensure_receiver_command_accepted(
    lines: &[String],
    command: &str,
    port: &str,
) -> Result<(), ReceiverSerialError> {
    for line in lines {
        let lowered = line.to_ascii_lowercase();
        if ERROR_MARKERS.iter().any(|marker| lowered.contains(marker)) {
            return Err(ReceiverSerialError {
                port: port.to_owned(),
                reason: format!("'{command}' was rejected: {line}"),
            });
        }
    }
    if command == TCAL_AUTO_OFF_COMMAND
        && !lines.iter().any(|line| {
            let lowered = line.to_ascii_lowercase();
            TCAL_AUTO_OFF_ACK_MARKERS
                .iter()
                .any(|marker| lowered.contains(marker))
        })
    {
        return Err(ReceiverSerialError {
            port: port.to_owned(),
            reason: format!("'{command}' was not acknowledged by receiver console"),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_tcal_auto_off_ack() {
        let lines =
            vec!["T-Cal auto-calibration disable request sent to all active trackers".to_owned()];
        ensure_receiver_command_accepted(&lines, TCAL_AUTO_OFF_COMMAND, "COM5").expect("valid ack");
    }

    #[test]
    fn rejects_unknown_command_and_silence() {
        let err = ensure_receiver_command_accepted(
            &["Unknown command".to_owned()],
            TCAL_AUTO_OFF_COMMAND,
            "COM5",
        )
        .expect_err("must reject");
        assert!(err.to_string().contains("rejected"));

        let silent = ensure_receiver_command_accepted(&[], TCAL_AUTO_OFF_COMMAND, "COM5")
            .expect_err("must require ack");
        assert!(silent.to_string().contains("not acknowledged"));
    }

    #[test]
    fn forbids_1200_baud_dfu_touch() {
        let settings = ReceiverSerialSettings {
            port: "COM5".to_owned(),
            baud: 1200,
            dry_run: true,
            ..Default::default()
        };
        let err = send_receiver_command(&settings, |_| {}).expect_err("1200 baud must fail");
        assert!(err.to_string().contains("DFU"));
    }
}

//! Non-overwriting CSV telemetry writer for calibration runs.

use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use thiserror::Error;

/// Failure opening or writing a calibration CSV log.
#[derive(Debug, Error)]
#[error("CSV log {path} failed: {reason}")]
pub struct CsvLogError {
    pub path: PathBuf,
    pub reason: String,
}

/// One structured CSV sample written during a calibration run.
#[derive(Debug, Clone, Copy)]
pub struct CsvSampleRow<'a> {
    pub elapsed_s: f64,
    pub phase: &'a str,
    pub target_c: f64,
    pub bed_actual_c: Option<f64>,
    pub bed_target_c: i32,
    pub rate_c_per_min: Option<f64>,
    pub hold_elapsed_s: f64,
    pub tracker_id: u8,
    pub temp_c: f64,
    pub packet_type: u8,
    pub raw_temp: u8,
    pub rssi: u8,
}

/// Buffered writer that refuses to overwrite existing calibration recordings.
#[derive(Debug)]
pub struct CsvLogger {
    path: PathBuf,
    writer: BufWriter<File>,
}

impl CsvLogger {
    /// Creates a brand-new CSV file, failing if the file already exists or its parent directory is missing.
    pub fn create_new(path: &Path) -> Result<Self, CsvLogError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
            && !parent.exists()
        {
            return Err(CsvLogError {
                path: path.to_path_buf(),
                reason: "parent directory does not exist".to_owned(),
            });
        }
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|err| CsvLogError {
                path: path.to_path_buf(),
                reason: if err.kind() == std::io::ErrorKind::AlreadyExists {
                    "already exists".to_owned()
                } else {
                    err.to_string()
                },
            })?;
        let mut writer = BufWriter::new(file);
        writeln!(
            writer,
            "elapsed_s,phase,target_c,bed_actual_c,bed_target_c,rate_c_per_min,hold_elapsed_s,tracker_id,temp_c,packet_type,raw_temp,rssi"
        )
        .map_err(|err| CsvLogError {
            path: path.to_path_buf(),
            reason: err.to_string(),
        })?;
        Ok(Self {
            path: path.to_path_buf(),
            writer,
        })
    }

    /// Appends one sample row to the buffered CSV stream.
    pub fn write_row(&mut self, row: CsvSampleRow<'_>) -> Result<(), CsvLogError> {
        let bed_actual = row
            .bed_actual_c
            .map(|v| format!("{v:.2}"))
            .unwrap_or_default();
        let rate = row
            .rate_c_per_min
            .map(|v| format!("{v:.3}"))
            .unwrap_or_default();
        writeln!(
            self.writer,
            "{:.3},{},{:.2},{},{},{},{:.1},{},{:.1},{},{},{}",
            row.elapsed_s,
            row.phase,
            row.target_c,
            bed_actual,
            row.bed_target_c,
            rate,
            row.hold_elapsed_s,
            row.tracker_id,
            row.temp_c,
            row.packet_type,
            row.raw_temp,
            row.rssi
        )
        .map_err(|err| CsvLogError {
            path: self.path.clone(),
            reason: err.to_string(),
        })
    }

    /// Flushes all buffered rows to disk.
    pub fn flush(&mut self) -> Result<(), CsvLogError> {
        self.writer.flush().map_err(|err| CsvLogError {
            path: self.path.clone(),
            reason: err.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_to_overwrite_existing_csv() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("temp_cal.csv");
        let mut logger = CsvLogger::create_new(&path).expect("create");
        logger
            .write_row(CsvSampleRow {
                elapsed_s: 12.5,
                phase: "ramping",
                target_c: 30.0,
                bed_actual_c: Some(36.2),
                bed_target_c: 37,
                rate_c_per_min: Some(0.49),
                hold_elapsed_s: 0.0,
                tracker_id: 2,
                temp_c: 29.5,
                packet_type: 0,
                raw_temp: 137,
                rssi: 210,
            })
            .expect("write row");
        logger.flush().expect("flush");

        let err = CsvLogger::create_new(&path).expect_err("must reject overwrite");
        assert!(err.to_string().contains("already exists"));
    }
}

//! Unified async calibration and hardware diagnostic runner shared by Desktop Native, Web, and CLI.

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use thiserror::Error;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::bambu::discovery::{DiscoveredPrinter, discover_printers_lan, discover_serial_for_host};
use crate::bambu::mqtt::{BambuBedClient, BambuSettings, BedControl};
use crate::config::{
    AppConfig, ConfigError, PrinterOverrides, PrinterSaveRequest, PrinterView, load_app_config,
    merge_printer_config, printer_views, remove_printer, save_app_config, upsert_printer,
};
use crate::csv_log::{CsvLogger, CsvSampleRow};
use crate::hid::{
    HidDeviceInfo, SlimeHidReader, TempSample, TemperatureSource, enumerate_slime_hid,
    format_hid_log,
};
use crate::masking::{mask_host, mask_serial};
use crate::serial::{
    ReceiverSerialSettings, SerialPortEntry, enumerate_serial_ports, send_receiver_command,
};
use crate::thermal::controller::{ControlInput, ControllerConfig, ThermalController};
use crate::thermal::hold::{HoldCriteria, HoldTickInput, HoldTracker};
use crate::thermal::rate::RateEstimator;
use crate::thermal::sim::{PlantConfig, SimulatedPlant};
use crate::types::{
    CalibrationMode, CalibrationPhase, CalibrationProfile, ChartPoint, LogEntry, LogLevel,
    RunAction, RunSnapshot, RunStatus, StartRunRequest, TrackerSnapshot, parse_tracker_ids,
};

const MAX_LOG_ENTRIES: usize = 600;
const MAX_CHART_POINTS: usize = 1800;
/// Fast-forward multiplier in GUI Simulation mode so operators can watch a full curve in ~25 seconds.
const SIM_TIME_SCALE: f64 = 40.0;
const SIM_TICK_INTERVAL_MS: u64 = 250;

/// Errors raised by [`CalibratorEngine`] operations.
#[derive(Debug, Error)]
pub enum EngineError {
    #[error("another hardware task is already running")]
    Busy,
    #[error("there is no active hardware task")]
    NotActive,
    #[error("{0}")]
    InvalidInput(String),
    #[error(transparent)]
    Config(#[from] ConfigError),
}

/// Hardware environment probe snapshot returned to UI and Web clients.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInventory {
    pub hid_receivers: Vec<HidDeviceInfo>,
    pub serial_ports: Vec<SerialPortEntry>,
}

/// Full initial state returned when Desktop Native or Web UI boots.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapState {
    pub config_path: String,
    pub printers: Vec<PrinterView>,
    pub defaults: CalibrationProfile,
    pub devices: DeviceInventory,
    pub run: RunSnapshot,
}

#[derive(Debug)]
struct ActiveTask {
    cancel: CancellationToken,
    handle: JoinHandle<()>,
}

/// Stateful, concurrency-safe engine owning configuration, device checks, and the active hardware task.
pub struct CalibratorEngine {
    config_path: PathBuf,
    snapshot_tx: watch::Sender<RunSnapshot>,
    snapshot_rx: watch::Receiver<RunSnapshot>,
    active: Mutex<Option<ActiveTask>>,
    log_seq: Mutex<u64>,
}

impl std::fmt::Debug for CalibratorEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CalibratorEngine")
            .field("config_path", &self.config_path)
            .finish_non_exhaustive()
    }
}

impl CalibratorEngine {
    #[must_use]
    pub fn new(config_path: PathBuf) -> Arc<Self> {
        let (snapshot_tx, snapshot_rx) = watch::channel(RunSnapshot::default());
        Arc::new(Self {
            config_path,
            snapshot_tx,
            snapshot_rx,
            active: Mutex::new(None),
            log_seq: Mutex::new(0),
        })
    }

    #[must_use]
    pub fn snapshot(&self) -> RunSnapshot {
        self.snapshot_rx.borrow().clone()
    }

    #[must_use]
    pub fn subscribe(&self) -> watch::Receiver<RunSnapshot> {
        self.snapshot_rx.clone()
    }

    pub fn load_config(&self) -> Result<AppConfig, ConfigError> {
        load_app_config(&self.config_path, false)
    }

    pub fn list_printers(&self) -> Result<Vec<PrinterView>, ConfigError> {
        Ok(printer_views(&self.load_config()?))
    }

    pub fn save_printer(
        &self,
        request: &PrinterSaveRequest,
    ) -> Result<Vec<PrinterView>, ConfigError> {
        let current = self.load_config()?;
        let updated = upsert_printer(&current, request)?;
        save_app_config(&self.config_path, &updated)?;
        Ok(printer_views(&updated))
    }

    pub fn delete_printer(&self, selector: &str) -> Result<Vec<PrinterView>, ConfigError> {
        let current = self.load_config()?;
        let updated = remove_printer(&current, selector)?;
        save_app_config(&self.config_path, &updated)?;
        Ok(printer_views(&updated))
    }

    #[must_use]
    pub fn scan_local_devices(&self) -> DeviceInventory {
        DeviceInventory {
            hid_receivers: enumerate_slime_hid().unwrap_or_default(),
            serial_ports: enumerate_serial_ports(),
        }
    }

    pub fn bootstrap(&self) -> Result<BootstrapState, ConfigError> {
        Ok(BootstrapState {
            config_path: self.config_path.display().to_string(),
            printers: self.list_printers()?,
            defaults: CalibrationProfile::default(),
            devices: self.scan_local_devices(),
            run: self.snapshot(),
        })
    }

    pub async fn discover_lan_printers(&self, port: u16) -> Vec<DiscoveredPrinter> {
        discover_printers_lan(port).await
    }

    /// Starts one exclusive background hardware or simulation run.
    pub fn start(self: &Arc<Self>, request: StartRunRequest) -> Result<RunSnapshot, EngineError> {
        if request.action == RunAction::Calibrate {
            request
                .profile
                .validate()
                .map_err(EngineError::InvalidInput)?;
        }
        if matches!(
            request.action,
            RunAction::PrinterStatus | RunAction::Calibrate | RunAction::SetBed | RunAction::Ramp
        ) && request
            .printer_selector
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .is_none()
            && !request.dry_run
        {
            return Err(EngineError::InvalidInput(
                "select a configured printer first".to_owned(),
            ));
        }

        let mut guard = self.active.lock().expect("active mutex poisoned");
        if let Some(existing) = guard.as_ref()
            && !existing.handle.is_finished()
        {
            return Err(EngineError::Busy);
        }

        let cancel = CancellationToken::new();
        let start_key = match request.action {
            RunAction::PrinterStatus => "backend.startPrinter",
            RunAction::ReadTemp => "backend.startTrackers",
            RunAction::Calibrate => "backend.startCalibration",
            RunAction::SetBed => "backend.startSetBed",
            RunAction::Ramp => "backend.startRamp",
            RunAction::SendTcalOff => "backend.startTcalOff",
        };
        let initial = RunSnapshot {
            status: RunStatus::Running,
            action: Some(request.action),
            phase: match request.action {
                RunAction::ReadTemp | RunAction::Calibrate => CalibrationPhase::Discovering,
                RunAction::SendTcalOff => CalibrationPhase::SendingTcalOff,
                _ => CalibrationPhase::Connecting,
            },
            dry_run: request.dry_run,
            message_key: start_key.to_owned(),
            end_temp_c: (request.action == RunAction::Calibrate)
                .then_some(request.profile.end_temp_c),
            target_rate_c_per_min: (request.action == RunAction::Calibrate)
                .then_some(request.profile.target_rate_c_per_min),
            ..Default::default()
        };
        let _ = self.snapshot_tx.send(initial.clone());

        let engine = Arc::clone(self);
        let cancel_child = cancel.clone();
        let handle = tokio::spawn(async move {
            engine.execute_task(request, cancel_child).await;
        });
        *guard = Some(ActiveTask { cancel, handle });
        Ok(initial)
    }

    /// Requests cooperative stop and guaranteed heat-off cleanup.
    pub fn stop(&self) -> Result<RunSnapshot, EngineError> {
        let guard = self.active.lock().expect("active mutex poisoned");
        let Some(task) = guard.as_ref() else {
            return Err(EngineError::NotActive);
        };
        if task.handle.is_finished() {
            return Err(EngineError::NotActive);
        }
        task.cancel.cancel();
        let snap = self.update_snapshot(|s| {
            s.status = RunStatus::Stopping;
            s.phase = CalibrationPhase::CoolingDown;
            s.message_key = "backend.stopping".to_owned();
            s.message_detail = None;
        });
        Ok(snap)
    }

    /// Cooperatively cancels any active task and waits up to `timeout` for heat-off cleanup to finish.
    pub async fn shutdown(&self, timeout: Duration) {
        let handle = {
            let mut guard = self.active.lock().expect("active mutex poisoned");
            if let Some(task) = guard.take() {
                task.cancel.cancel();
                Some(task.handle)
            } else {
                None
            }
        };
        if let Some(handle) = handle {
            let _ = tokio::time::timeout(timeout, handle).await;
        }
    }

    fn update_snapshot<F: FnOnce(&mut RunSnapshot)>(&self, f: F) -> RunSnapshot {
        let mut next = self.snapshot_rx.borrow().clone();
        f(&mut next);
        let _ = self.snapshot_tx.send(next.clone());
        next
    }

    fn push_log(&self, level: LogLevel, text: impl Into<String>) {
        let text = text.into();
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        let seq = {
            let mut s = self.log_seq.lock().expect("log seq mutex");
            *s += 1;
            *s
        };
        let entry = LogEntry {
            seq,
            time: chrono::Local::now().format("%H:%M:%S").to_string(),
            level,
            text: trimmed.to_owned(),
        };
        self.update_snapshot(|snap| {
            snap.logs.push(entry);
            if snap.logs.len() > MAX_LOG_ENTRIES {
                let drop_count = snap.logs.len() - MAX_LOG_ENTRIES;
                snap.logs.drain(..drop_count);
            }
        });
    }

    async fn execute_task(self: Arc<Self>, request: StartRunRequest, cancel: CancellationToken) {
        let started = Instant::now();
        let result = match request.action {
            RunAction::PrinterStatus => self.run_printer_status(&request, &cancel).await,
            RunAction::ReadTemp => self.run_read_temp(&request, &cancel).await,
            RunAction::Calibrate => self.run_calibration(&request, &cancel, started).await,
            RunAction::SetBed => self.run_set_bed(&request).await,
            RunAction::Ramp => self.run_open_loop_ramp(&request, &cancel, started).await,
            RunAction::SendTcalOff => self.run_send_tcal_off(&request).await,
        };

        let elapsed = started.elapsed().as_secs_f64();
        match result {
            Ok(TaskOutcome::Succeeded { message_key }) => {
                self.update_snapshot(|s| {
                    s.status = RunStatus::Succeeded;
                    s.phase = CalibrationPhase::Completed;
                    s.elapsed_seconds = elapsed;
                    s.eta_seconds = Some(0.0);
                    s.progress_percent = Some(100.0);
                    s.message_key = message_key;
                    s.message_detail = None;
                });
            }
            Ok(TaskOutcome::Cancelled) => {
                self.push_log(LogLevel::Event, "Task stopped; heat-off cleanup finished.");
                self.update_snapshot(|s| {
                    s.status = RunStatus::Cancelled;
                    s.phase = CalibrationPhase::Stopped;
                    s.elapsed_seconds = elapsed;
                    s.eta_seconds = None;
                    s.message_key = "backend.cancelled".to_owned();
                    s.message_detail = None;
                });
            }
            Err(err) => {
                self.push_log(LogLevel::Error, format!("ERROR: {err}"));
                self.update_snapshot(|s| {
                    s.status = RunStatus::Failed;
                    s.phase = CalibrationPhase::Failed;
                    s.elapsed_seconds = elapsed;
                    s.eta_seconds = None;
                    s.message_key = "backend.error".to_owned();
                    s.message_detail = Some(err);
                });
            }
        }
    }

    async fn build_live_printer(
        &self,
        request: &StartRunRequest,
        log_tx: mpsc::UnboundedSender<String>,
    ) -> Result<BambuBedClient, String> {
        let cfg = self.load_config().map_err(|e| e.to_string())?;
        let merged = merge_printer_config(
            &PrinterOverrides {
                printer_selector: request.printer_selector.clone(),
                ..Default::default()
            },
            &cfg,
        )
        .map_err(|e| e.to_string())?;

        if request.dry_run {
            let settings = BambuSettings {
                host: merged.host.unwrap_or_else(|| "127.0.0.1".to_owned()),
                serial: merged
                    .serial
                    .unwrap_or_else(|| "SIM_PRINTER_0001".to_owned()),
                access_code: merged.access_code.unwrap_or_else(|| "SIM_CODE".to_owned()),
                port: merged.port,
                qos: merged.qos,
                dry_run: true,
                raw_report: merged.raw_report,
                insecure_tls: merged.insecure_tls,
                tls_fingerprint: merged.tls_fingerprint,
            };
            return Ok(BambuBedClient::new(settings, log_tx));
        }

        let access_code = merged
            .access_code
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| "LAN access code is required for this printer".to_owned())?;

        let (host, serial) = match (merged.host, merged.serial) {
            (Some(h), Some(s)) => (h, s),
            (Some(h), None) => {
                self.push_log(
                    LogLevel::Info,
                    format!(
                        "Serial not configured; detecting from TLS on {}",
                        mask_host(&h)
                    ),
                );
                let detected = discover_serial_for_host(&h, merged.port, Duration::from_secs(6))
                    .await
                    .map_err(|e| e.to_string())?;
                self.push_log(
                    LogLevel::Info,
                    format!("Detected printer serial {}", mask_serial(&detected)),
                );
                (h, detected)
            }
            (None, maybe_serial) => {
                self.push_log(
                    LogLevel::Info,
                    "Host IP not configured; scanning local private network for Bambu printers",
                );
                let mut found = discover_printers_lan(merged.port).await;
                if let Some(ref want) = maybe_serial {
                    found.retain(|p| p.serial == *want);
                }
                match found.as_slice() {
                    [only] => {
                        self.push_log(
                            LogLevel::Info,
                            format!(
                                "Discovered printer {} ({})",
                                mask_host(&only.host),
                                only.masked_serial
                            ),
                        );
                        (only.host.clone(), only.serial.clone())
                    }
                    [] => {
                        return Err(
                            "No Bambu printer found on the local network; enable LAN mode or enter its IP address"
                                .to_owned(),
                        );
                    }
                    many => {
                        let hosts = many
                            .iter()
                            .map(|p| mask_host(&p.host))
                            .collect::<Vec<_>>()
                            .join(", ");
                        return Err(format!(
                            "Multiple Bambu printers discovered ({hosts}); specify the printer IP address"
                        ));
                    }
                }
            }
        };

        Ok(BambuBedClient::new(
            BambuSettings {
                host,
                serial,
                access_code,
                port: merged.port,
                qos: merged.qos,
                dry_run: false,
                raw_report: merged.raw_report,
                insecure_tls: merged.insecure_tls,
                tls_fingerprint: merged.tls_fingerprint,
            },
            log_tx,
        ))
    }

    fn spawn_log_forwarder(self: &Arc<Self>) -> mpsc::UnboundedSender<String> {
        let (tx, mut rx) = mpsc::unbounded_channel::<String>();
        let engine = Arc::clone(self);
        tokio::spawn(async move {
            while let Some(line) = rx.recv().await {
                engine.push_log(LogLevel::Info, line);
            }
        });
        tx
    }

    async fn run_printer_status(
        self: &Arc<Self>,
        request: &StartRunRequest,
        cancel: &CancellationToken,
    ) -> Result<TaskOutcome, String> {
        let log_tx = self.spawn_log_forwarder();
        let mut printer = self.build_live_printer(request, log_tx).await?;
        printer.connect().await.map_err(|e| e.to_string())?;
        let res = async {
            printer.request_status().await.map_err(|e| e.to_string())?;
            if !request.dry_run {
                let deadline = Instant::now() + Duration::from_secs(4);
                while Instant::now() < deadline {
                    if cancel.is_cancelled() {
                        return Ok(TaskOutcome::Cancelled);
                    }
                    let rep = printer.latest_report();
                    if let Some(bed) = rep.bed_temper {
                        self.update_snapshot(|s| {
                            s.bed_actual_c = Some(bed);
                            s.bed_target_c = rep.bed_target_temper.map(|v| v.round() as i32);
                        });
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(200)).await;
                }
            } else {
                self.update_snapshot(|s| {
                    s.bed_actual_c = Some(request.profile.sim_ambient_c);
                    s.bed_target_c = Some(0);
                });
            }
            Ok(TaskOutcome::Succeeded {
                message_key: "backend.printerOk".to_owned(),
            })
        }
        .await;
        printer.close().await;
        res
    }

    async fn run_set_bed(
        self: &Arc<Self>,
        request: &StartRunRequest,
    ) -> Result<TaskOutcome, String> {
        let target = request
            .set_bed_temp_c
            .ok_or_else(|| "set_bed_temp_c is required".to_owned())?;
        let log_tx = self.spawn_log_forwarder();
        let mut printer = self.build_live_printer(request, log_tx).await?;
        printer.connect().await.map_err(|e| e.to_string())?;
        let res = async {
            printer.set_nozzle(0).await.map_err(|e| e.to_string())?;
            printer.set_bed(target).await.map_err(|e| e.to_string())?;
            if !request.dry_run {
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
            printer.request_status().await.map_err(|e| e.to_string())?;
            self.update_snapshot(|s| {
                s.bed_target_c = Some(target);
                s.bed_off_confirmed = (target == 0).then_some(true);
            });
            Ok(TaskOutcome::Succeeded {
                message_key: "backend.printerOk".to_owned(),
            })
        }
        .await;
        printer.close().await;
        res
    }

    async fn run_send_tcal_off(
        self: &Arc<Self>,
        request: &StartRunRequest,
    ) -> Result<TaskOutcome, String> {
        let settings = ReceiverSerialSettings {
            port: request.profile.receiver_serial_port.clone(),
            baud: request.profile.receiver_serial_baud,
            command: request.profile.tcal_off_command.clone(),
            dry_run: request.dry_run,
            ..Default::default()
        };
        let engine = Arc::clone(self);
        let res = tokio::task::spawn_blocking(move || {
            send_receiver_command(&settings, |line| {
                engine.push_log(LogLevel::Event, line);
            })
        })
        .await
        .map_err(|err| format!("serial task failed: {err}"))?;
        res.map_err(|e| e.to_string())?;
        self.update_snapshot(|s| s.tcal_off_failed = false);
        Ok(TaskOutcome::Succeeded {
            message_key: "backend.tcalOffDone".to_owned(),
        })
    }

    async fn run_read_temp(
        self: &Arc<Self>,
        request: &StartRunRequest,
        cancel: &CancellationToken,
    ) -> Result<TaskOutcome, String> {
        let selected_filter =
            parse_tracker_ids(&request.profile.tracker_ids).map_err(|e| e.to_string())?;
        if request.dry_run {
            let plant = SimulatedPlant::new(PlantConfig::realistic(request.profile.sim_ambient_c));
            let readings = plant.tracker_readings();
            let trackers: Vec<TrackerSnapshot> = readings
                .iter()
                .map(|&(id, temp_c, _)| TrackerSnapshot {
                    tracker_id: id,
                    temp_c,
                    packet_type: 0,
                    rssi: 205,
                    age_seconds: 0.0,
                    stale: false,
                    selected: selected_filter.as_ref().is_none_or(|f| f.contains(&id)),
                    in_band: true,
                })
                .collect();
            let mean =
                trackers.iter().map(|t| t.temp_c).sum::<f64>() / trackers.len().max(1) as f64;
            let min = trackers
                .iter()
                .map(|t| t.temp_c)
                .fold(f64::INFINITY, f64::min);
            let max = trackers
                .iter()
                .map(|t| t.temp_c)
                .fold(f64::NEG_INFINITY, f64::max);
            self.push_log(
                LogLevel::Event,
                format!(
                    "Simulated {} trackers: mean={mean:.1}C (min={min:.1}C, max={max:.1}C)",
                    trackers.len()
                ),
            );
            self.update_snapshot(|s| {
                s.tracker_mean_c = Some(mean);
                s.tracker_min_c = Some(min);
                s.tracker_max_c = Some(max);
                s.trackers = trackers;
            });
            tokio::time::sleep(Duration::from_millis(350)).await;
            return Ok(TaskOutcome::Succeeded {
                message_key: "backend.trackersDone".to_owned(),
            });
        }

        let selector = request.profile.hid_selector.clone();
        let (mut reader, devices) =
            tokio::task::spawn_blocking(move || SlimeHidReader::open(&selector))
                .await
                .map_err(|e| format!("HID worker failed: {e}"))?
                .map_err(|e| e.to_string())?;
        for info in &devices {
            self.push_log(LogLevel::Info, format_hid_log(info));
        }

        let read_secs = if request.read_seconds.is_finite() {
            request.read_seconds.clamp(1.0, 120.0)
        } else {
            10.0
        };
        let cancel_rx = cancel.clone();
        let (sample_tx, mut sample_rx) = mpsc::unbounded_channel::<TempSample>();
        let reader_handle = tokio::task::spawn_blocking(move || {
            let deadline = Instant::now() + Duration::from_secs_f64(read_secs);
            while Instant::now() < deadline && !cancel_rx.is_cancelled() {
                match reader.read_samples(Duration::from_millis(250)) {
                    Ok(samples) => {
                        for sample in samples {
                            let _ = sample_tx.send(sample);
                        }
                    }
                    Err(err) => return Err(err.to_string()),
                }
            }
            Ok(())
        });

        let mut latest: BTreeMap<u8, TempSample> = BTreeMap::new();
        let mut ticker = tokio::time::interval(Duration::from_millis(500));
        loop {
            tokio::select! {
                maybe = sample_rx.recv() => {
                    match maybe {
                        Some(sample) => {
                            if selected_filter.as_ref().is_none_or(|f| f.contains(&sample.tracker_id)) {
                                latest.insert(sample.tracker_id, sample);
                            }
                        }
                        None => break,
                    }
                }
                _ = ticker.tick() => {
                    if !latest.is_empty() {
                        self.publish_tracker_table(&latest, None, request.profile.stale_seconds, None);
                    }
                }
            }
        }
        let reader_res = reader_handle
            .await
            .map_err(|e| format!("HID read join error: {e}"))?;
        reader_res?;
        if cancel.is_cancelled() {
            return Ok(TaskOutcome::Cancelled);
        }
        self.publish_tracker_table(&latest, None, request.profile.stale_seconds, None);
        if latest.is_empty() {
            return Err(
                "No tracker temperature packets were received from the SlimeNRF receiver"
                    .to_owned(),
            );
        }
        if let Some((neg_id, neg_t)) = latest
            .values()
            .find(|s| s.temp_c < 0.0)
            .map(|s| (s.tracker_id, s.temp_c))
        {
            self.push_log(
                LogLevel::Warn,
                format!(
                    "Tracker #{neg_id} reported negative temperature ({neg_t:.1}C): magnetic heat bed likely triggered magnetometer disturbance inversion. Run 'send all mag off' before calibrating."
                ),
            );
        }
        Ok(TaskOutcome::Succeeded {
            message_key: "backend.trackersDone".to_owned(),
        })
    }

    async fn run_open_loop_ramp(
        self: &Arc<Self>,
        request: &StartRunRequest,
        cancel: &CancellationToken,
        started: Instant,
    ) -> Result<TaskOutcome, String> {
        let log_tx = self.spawn_log_forwarder();
        let mut printer = self.build_live_printer(request, log_tx).await?;
        printer.connect().await.map_err(|e| e.to_string())?;
        let mut cancelled = false;
        let run_result: Result<(), String> = async {
            printer.set_nozzle(0).await.map_err(|e| e.to_string())?;
            let start = request.profile.start_temp_c.round() as i32;
            let end = request.profile.end_temp_c.round() as i32;
            let step = request.profile.step_temp_c.round().max(1.0) as i32;
            let mut target = start;
            while target <= end {
                if cancel.is_cancelled() {
                    cancelled = true;
                    break;
                }
                self.push_log(LogLevel::Event, format!("Ramp set bed target {target}C"));
                printer.set_bed(target).await.map_err(|e| e.to_string())?;
                self.update_snapshot(|s| {
                    s.phase = CalibrationPhase::Ramping;
                    s.bed_target_c = Some(target);
                    s.stage_target_c = Some(f64::from(target));
                    s.elapsed_seconds = started.elapsed().as_secs_f64();
                });
                let wait_s = if target >= end {
                    request.profile.final_hold_seconds
                } else {
                    request.profile.step_hold_seconds
                };
                if !request.dry_run {
                    tokio::select! {
                        _ = cancel.cancelled() => {
                            cancelled = true;
                            break;
                        }
                        _ = tokio::time::sleep(Duration::from_secs(u64::from(wait_s))) => {}
                    }
                }
                target += step;
            }
            Ok(())
        }
        .await;

        self.perform_guaranteed_heat_off(
            &mut printer,
            request.profile.turn_off_heat_on_finish || cancelled || run_result.is_err(),
        )
        .await;
        printer.close().await;
        run_result?;
        if cancelled {
            Ok(TaskOutcome::Cancelled)
        } else {
            Ok(TaskOutcome::Succeeded {
                message_key: "backend.calibrationDone".to_owned(),
            })
        }
    }

    async fn run_calibration(
        self: &Arc<Self>,
        request: &StartRunRequest,
        cancel: &CancellationToken,
        started: Instant,
    ) -> Result<TaskOutcome, String> {
        if request.dry_run {
            return self
                .run_simulated_calibration(request, cancel, started)
                .await;
        }
        self.run_live_calibration(request, cancel, started).await
    }

    async fn run_simulated_calibration(
        self: &Arc<Self>,
        request: &StartRunRequest,
        cancel: &CancellationToken,
        started: Instant,
    ) -> Result<TaskOutcome, String> {
        let profile = &request.profile;
        let mut plant = SimulatedPlant::new(PlantConfig::realistic(profile.sim_ambient_c));
        let initial_readings = plant.tracker_readings();
        let selected_ids: Vec<u8> = match parse_tracker_ids(&profile.tracker_ids)? {
            Some(ids) => ids,
            None => initial_readings.iter().map(|r| r.0).collect(),
        };
        if selected_ids.is_empty() {
            return Err("No trackers selected for simulation".to_owned());
        }
        let selected_readings: Vec<(u8, f64)> = initial_readings
            .iter()
            .filter(|r| selected_ids.contains(&r.0))
            .map(|r| (r.0, r.1))
            .collect();
        if selected_readings.len() != selected_ids.len() {
            return Err("Selected tracker IDs were not present in simulated receiver".to_owned());
        }

        let mean0 =
            selected_readings.iter().map(|r| r.1).sum::<f64>() / selected_readings.len() as f64;
        self.push_log(
            LogLevel::Event,
            format!(
                "SIMULATION started (ambient={:.1}C, {SIM_TIME_SCALE:.0}x physics speed, no real hardware). Trackers={selected_ids:?} initial={mean0:.1}C",
                profile.sim_ambient_c
            ),
        );
        self.push_log(LogLevel::Info, "DRY CONNECT 127.0.0.1:8883");

        let steps = build_stage_plan(profile, mean0);
        let total_steps = steps.len() as u32;
        let mut ctrl = ThermalController::new(
            ControllerConfig {
                target_rate_c_per_min: profile.target_rate_c_per_min,
                max_bed_temp_c: profile.max_bed_temp_c,
                ..Default::default()
            },
            mean0,
            Some(plant.bed_actual_c()),
        );
        let mut rate_est = RateEstimator::new(75.0, 20.0);
        let mut sim_elapsed_s = 0.0_f64;
        let mut chart = VecDeque::<ChartPoint>::with_capacity(MAX_CHART_POINTS);
        let mut last_chart_s = -10.0_f64;

        let step_dt_sim = SIM_TIME_SCALE * (SIM_TICK_INTERVAL_MS as f64 / 1000.0);
        let sub_ticks = step_dt_sim.round().max(1.0) as usize;

        for (step_idx, stage) in steps.iter().enumerate() {
            let mut hold =
                HoldTracker::new(build_hold_criteria(profile, stage, selected_readings.len()));
            self.push_log(
                LogLevel::Event,
                format!(
                    "Stage {}/{}: target {:.1}C (hold {}s{})",
                    step_idx + 1,
                    total_steps,
                    stage.goal_c,
                    stage.hold_seconds,
                    if stage.is_final {
                        ", final T-Cal stage"
                    } else {
                        ""
                    }
                ),
            );

            loop {
                if cancel.is_cancelled() {
                    self.push_log(
                        LogLevel::Event,
                        "SIMULATION turning printer heat off (M104 S0, M140 S0)",
                    );
                    plant.set_bed_target(0);
                    self.update_snapshot(|s| {
                        s.bed_target_c = Some(0);
                        s.bed_off_confirmed = Some(true);
                    });
                    return Ok(TaskOutcome::Cancelled);
                }

                let mut last_hold_snap = None;
                let mut last_ctrl_out = None;
                let mut latest_readings = Vec::new();
                let mut mean_c = mean0;
                let mut min_c = mean0;
                let mut max_c = mean0;

                for _ in 0..sub_ticks {
                    sim_elapsed_s += 1.0;
                    plant.step(1.0);
                    latest_readings = plant
                        .tracker_readings()
                        .into_iter()
                        .filter(|r| selected_ids.contains(&r.0))
                        .collect();
                    mean_c = latest_readings.iter().map(|r| r.1).sum::<f64>()
                        / latest_readings.len() as f64;
                    min_c = latest_readings
                        .iter()
                        .map(|r| r.1)
                        .fold(f64::INFINITY, f64::min);
                    max_c = latest_readings
                        .iter()
                        .map(|r| r.1)
                        .fold(f64::NEG_INFINITY, f64::max);
                    rate_est.push(sim_elapsed_s, mean_c);

                    let fresh: Vec<(u8, f64)> =
                        latest_readings.iter().map(|r| (r.0, r.1)).collect();
                    let hold_snap = hold.tick(HoldTickInput {
                        dt_s: 1.0,
                        fresh_temps: &fresh,
                        missing_ids: &[],
                        measured_rate_c_per_min: rate_est.rate_c_per_minute(),
                        rate_window_span_s: rate_est.span_seconds(),
                        bed_actual_c: Some(plant.bed_actual_c()),
                        bed_cmd_c: ctrl.current_bed_command_c(),
                    });
                    let out = ctrl.step(ControlInput {
                        dt_s: 1.0,
                        tracker_mean_c: mean_c,
                        tracker_max_c: max_c,
                        any_tracker_stale: false,
                        measured_rate_c_per_s: rate_est.rate_c_per_second(),
                        rate_maturity: rate_est.maturity(),
                        bed_actual_c: Some(plant.bed_actual_c()),
                        stage_goal_c: stage.goal_c,
                        stage_span_c: stage.span_c,
                        final_end_temp_c: profile.end_temp_c,
                        is_holding: hold_snap.is_holding_or_grace,
                    });
                    if let Some(cmd) = out.publish_bed_c {
                        plant.set_bed_target(cmd);
                    }
                    if sim_elapsed_s - last_chart_s >= 5.0 {
                        last_chart_s = sim_elapsed_s;
                        push_chart_point(
                            &mut chart,
                            ChartPoint {
                                elapsed_s: sim_elapsed_s,
                                tracker_mean_c: mean_c,
                                tracker_min_c: min_c,
                                tracker_max_c: max_c,
                                target_temp_c: out.reference_temp_c,
                                bed_actual_c: Some(plant.bed_actual_c()),
                                bed_target_c: f64::from(out.bed_command_c),
                                rate_c_per_min: rate_est.rate_c_per_minute(),
                            },
                        );
                    }
                    let done = hold_snap.is_completed;
                    last_hold_snap = Some(hold_snap);
                    last_ctrl_out = Some(out);
                    if done {
                        break;
                    }
                }

                let hold_snap = last_hold_snap.expect("at least one substep");
                let out = last_ctrl_out.expect("at least one substep");
                let phase = if hold_snap.is_holding_or_grace {
                    if stage.is_final {
                        CalibrationPhase::FinalHold
                    } else {
                        CalibrationPhase::Holding
                    }
                } else {
                    CalibrationPhase::Ramping
                };
                let eta_s = estimate_remaining_seconds(
                    &steps[step_idx..],
                    mean_c,
                    profile.target_rate_c_per_min,
                    hold_snap.elapsed_s,
                );
                let progress = compute_progress_percent(
                    mean0,
                    profile.end_temp_c,
                    mean_c,
                    stage.is_final,
                    hold_snap.elapsed_s,
                    hold_snap.target_s,
                );

                let trackers: Vec<TrackerSnapshot> = latest_readings
                    .iter()
                    .map(|&(id, temp_c, _)| TrackerSnapshot {
                        tracker_id: id,
                        temp_c,
                        packet_type: 0,
                        rssi: 208,
                        age_seconds: 0.0,
                        stale: false,
                        selected: true,
                        in_band: (temp_c - stage.goal_c).abs() <= profile.hold_tolerance_c.max(1.0),
                    })
                    .collect();

                self.update_snapshot(|s| {
                    s.phase = phase;
                    s.elapsed_seconds = started.elapsed().as_secs_f64();
                    s.eta_seconds = Some(eta_s);
                    s.progress_percent = Some(progress);
                    s.current_step_index = Some((step_idx + 1) as u32);
                    s.total_steps = Some(total_steps);
                    s.stage_target_c = Some(stage.goal_c);
                    s.reference_temp_c = Some(out.reference_temp_c);
                    s.end_temp_c = Some(profile.end_temp_c);
                    s.tracker_mean_c = Some(mean_c);
                    s.tracker_min_c = Some(min_c);
                    s.tracker_max_c = Some(max_c);
                    s.measured_rate_c_per_min = rate_est.rate_c_per_minute();
                    s.target_rate_c_per_min = Some(out.desired_rate_c_per_min);
                    s.ambient_offset_c = Some(out.ambient_offset_c);
                    s.bed_actual_c = Some(plant.bed_actual_c());
                    s.bed_target_c = Some(out.bed_command_c);
                    s.hold_elapsed_seconds = hold_snap.elapsed_s;
                    s.hold_target_seconds = hold_snap.target_s;
                    s.hold_paused = hold_snap.is_paused;
                    s.hold_pause_reason = hold_snap.pause_reason.clone();
                    s.trackers = trackers;
                    s.chart = chart.iter().copied().collect();
                    s.message_key = match phase {
                        CalibrationPhase::FinalHold => "backend.finalHold".to_owned(),
                        CalibrationPhase::Holding => "backend.holding".to_owned(),
                        _ => "backend.ramping".to_owned(),
                    };
                });

                if hold_snap.is_completed {
                    self.push_log(
                        LogLevel::Event,
                        format!(
                            "Stage {}/{total_steps} complete (sim_t={sim_elapsed_s:.0}s, mean={mean_c:.1}C, bed={:.1}C, d_hat={:+.1}C)",
                            step_idx + 1,
                            plant.bed_actual_c(),
                            out.ambient_offset_c
                        ),
                    );
                    break;
                }
                if sim_elapsed_s > 10_800.0 {
                    return Err("Simulation exceeded 3-hour safety timeout".to_owned());
                }
                tokio::time::sleep(Duration::from_millis(SIM_TICK_INTERVAL_MS)).await;
            }
        }

        if profile.final_tcal_auto_off {
            self.push_log(
                LogLevel::Event,
                format!("SERIAL DRY RUN: {}", profile.tcal_off_command),
            );
        }
        self.push_log(
            LogLevel::Event,
            "SIMULATION turning printer heat off (M104 S0, M140 S0)",
        );
        self.update_snapshot(|s| {
            s.bed_target_c = Some(0);
            s.bed_off_confirmed = Some(true);
        });
        Ok(TaskOutcome::Succeeded {
            message_key: "backend.calibrationDone".to_owned(),
        })
    }

    async fn run_live_calibration(
        self: &Arc<Self>,
        request: &StartRunRequest,
        cancel: &CancellationToken,
        started: Instant,
    ) -> Result<TaskOutcome, String> {
        let profile = &request.profile;
        let selected_filter = parse_tracker_ids(&profile.tracker_ids)?;

        let selector = profile.hid_selector.clone();
        let (mut reader, devices) =
            tokio::task::spawn_blocking(move || SlimeHidReader::open(&selector))
                .await
                .map_err(|e| format!("HID worker failed: {e}"))?
                .map_err(|e| e.to_string())?;
        for info in &devices {
            self.push_log(LogLevel::Info, format_hid_log(info));
        }

        let hid_stop = CancellationToken::new();
        let _hid_drop_guard = hid_stop.clone().drop_guard();
        let hid_stop_child = hid_stop.clone();
        let (sample_tx, mut sample_rx) = mpsc::unbounded_channel::<Result<TempSample, String>>();
        let reader_handle = tokio::task::spawn_blocking(move || {
            while !hid_stop_child.is_cancelled() && !sample_tx.is_closed() {
                match reader.read_samples(Duration::from_millis(250)) {
                    Ok(samples) => {
                        for sample in samples {
                            if sample_tx.send(Ok(sample)).is_err() {
                                return;
                            }
                        }
                    }
                    Err(err) => {
                        let _ = sample_tx.send(Err(err.to_string()));
                        return;
                    }
                }
            }
        });

        let result = self
            .run_live_calibration_inner(request, cancel, started, selected_filter, &mut sample_rx)
            .await;

        hid_stop.cancel();
        let _ = reader_handle.await;
        result
    }

    async fn run_live_calibration_inner(
        self: &Arc<Self>,
        request: &StartRunRequest,
        cancel: &CancellationToken,
        started: Instant,
        selected_filter: Option<Vec<u8>>,
        sample_rx: &mut mpsc::UnboundedReceiver<Result<TempSample, String>>,
    ) -> Result<TaskOutcome, String> {
        let profile = &request.profile;
        let mut latest_temps: BTreeMap<u8, TempSample> = BTreeMap::new();

        self.push_log(
            LogLevel::Event,
            format!(
                "Discovering trackers for {:.1}s...",
                profile.discover_seconds
            ),
        );
        let discover_deadline = Instant::now() + Duration::from_secs_f64(profile.discover_seconds);
        while Instant::now() < discover_deadline {
            if cancel.is_cancelled() {
                return Ok(TaskOutcome::Cancelled);
            }
            let remaining = discover_deadline.saturating_duration_since(Instant::now());
            match tokio::time::timeout(remaining.min(Duration::from_millis(250)), sample_rx.recv())
                .await
            {
                Ok(Some(Ok(sample))) => {
                    latest_temps.insert(sample.tracker_id, sample);
                }
                Ok(Some(Err(err))) => return Err(err),
                Ok(None) => return Err("HID temperature stream closed unexpectedly".to_owned()),
                Err(_) => {}
            }
        }

        let selected_ids: Vec<u8> = match selected_filter {
            Some(ids) => {
                let missing: Vec<u8> = ids
                    .iter()
                    .copied()
                    .filter(|id| !latest_temps.contains_key(id))
                    .collect();
                if !missing.is_empty() {
                    return Err(format!(
                        "No temperature packets seen for selected trackers {missing:?}"
                    ));
                }
                ids
            }
            None => latest_temps.keys().copied().collect(),
        };
        if selected_ids.is_empty() {
            return Err("No tracker temperatures were seen during discovery".to_owned());
        }

        if let Some(neg) = selected_ids
            .iter()
            .filter_map(|id| latest_temps.get(id))
            .find(|s| s.temp_c < 0.0)
        {
            return Err(format!(
                "Tracker #{} reported {:.1}C (negative indoor reading caused by magnetic heat-bed disturbance). Disable magnetometer ('send all mag off') before heating.",
                neg.tracker_id, neg.temp_c
            ));
        }

        let mean0 = selected_ids
            .iter()
            .map(|id| latest_temps[id].temp_c)
            .sum::<f64>()
            / selected_ids.len() as f64;
        self.push_log(
            LogLevel::Event,
            format!("Selected trackers {selected_ids:?}, initial mean={mean0:.1}C"),
        );

        let mut csv_logger = match profile
            .csv_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(path) => Some(CsvLogger::create_new(Path::new(path)).map_err(|e| e.to_string())?),
            None => None,
        };

        self.update_snapshot(|s| {
            s.phase = CalibrationPhase::Connecting;
            s.message_key = "backend.connectingPrinter".to_owned();
        });
        let log_tx = self.spawn_log_forwarder();
        let mut printer = self.build_live_printer(request, log_tx).await?;
        printer.connect().await.map_err(|e| e.to_string())?;

        let mut cancelled = cancel.is_cancelled();
        let run_result: Result<(), String> = if cancelled {
            Ok(())
        } else {
            async {
            // Drain HID backlog accumulated during printer TLS/MQTT connect before tick 1.
            while let Ok(item) = sample_rx.try_recv() {
                let sample = item?;
                if selected_ids.contains(&sample.tracker_id) && sample.temp_c < 0.0 {
                    return Err(format!(
                        "Tracker #{} reported negative temperature ({:.1}C) (magnetic disturbance inversion). Stopping heat for safety.",
                        sample.tracker_id, sample.temp_c
                    ));
                }
                latest_temps.insert(sample.tracker_id, sample);
            }

            printer.set_nozzle(0).await.map_err(|e| e.to_string())?;
            let _ = printer.request_status().await;

            let steps = build_stage_plan(profile, mean0);
            let total_steps = steps.len() as u32;
            let initial_bed = printer.latest_report().fresh_bed_temper(Duration::from_secs(15));
            let mut ctrl = ThermalController::new(
                ControllerConfig {
                    target_rate_c_per_min: profile.target_rate_c_per_min,
                    max_bed_temp_c: profile.max_bed_temp_c,
                    ..Default::default()
                },
                mean0,
                initial_bed,
            );
            let mut rate_est = RateEstimator::new(75.0, 20.0);
            let mut chart = VecDeque::<ChartPoint>::with_capacity(MAX_CHART_POINTS);
            let mut last_chart_s = -10.0_f64;
            let mut last_status_poll = Instant::now();
            let mut last_log_at = Instant::now();
            let mut last_tick = Instant::now();
            let mut continuous_stale_s = 0.0_f64;
            let stale_abort_limit_s = (profile.stale_reset_seconds * 3.0).max(90.0);
            let mut ticker = tokio::time::interval_at(
                tokio::time::Instant::now() + Duration::from_secs(1),
                Duration::from_secs(1),
            );
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

            for (step_idx, stage) in steps.iter().enumerate() {
                let mut hold = HoldTracker::new(build_hold_criteria(profile, stage, selected_ids.len()));
                self.push_log(
                    LogLevel::Event,
                    format!(
                        "Stage {}/{total_steps}: target {:.1}C (hold {}s{})",
                        step_idx + 1,
                        stage.goal_c,
                        stage.hold_seconds,
                        if stage.is_final { ", final T-Cal stage" } else { "" }
                    ),
                );

                loop {
                    tokio::select! {
                        biased;
                        _ = cancel.cancelled() => {
                            cancelled = true;
                            return Ok(());
                        }
                        maybe = sample_rx.recv() => {
                            match maybe {
                                Some(Ok(sample)) => {
                                    if selected_ids.contains(&sample.tracker_id) && sample.temp_c < 0.0 {
                                        return Err(format!(
                                            "Tracker #{} reported negative temperature ({:.1}C) mid-run (magnetic disturbance inversion). Stopping heat for safety.",
                                            sample.tracker_id, sample.temp_c
                                        ));
                                    }
                                    latest_temps.insert(sample.tracker_id, sample);
                                    if selected_ids.contains(&sample.tracker_id)
                                        && let Some(csv) = csv_logger.as_mut()
                                    {
                                        let snap = self.snapshot();
                                        csv.write_row(CsvSampleRow {
                                            elapsed_s: started.elapsed().as_secs_f64(),
                                            phase: snap.phase.as_csv_str(),
                                            target_c: stage.goal_c,
                                            bed_actual_c: snap.bed_actual_c,
                                            bed_target_c: ctrl.current_bed_command_c(),
                                            rate_c_per_min: rate_est.rate_c_per_minute(),
                                            hold_elapsed_s: snap.hold_elapsed_seconds,
                                            tracker_id: sample.tracker_id,
                                            temp_c: sample.temp_c,
                                            packet_type: sample.packet_type,
                                            raw_temp: sample.raw_temp,
                                            rssi: sample.rssi,
                                        }).map_err(|e| e.to_string())?;
                                    }
                                }
                                Some(Err(err)) => return Err(err),
                                None => return Err("HID receiver stream ended unexpectedly".to_owned()),
                            }
                        }
                        _ = ticker.tick() => {
                            let now = Instant::now();
                            let dt_s = now.duration_since(last_tick).as_secs_f64().clamp(0.1, 5.0);
                            last_tick = now;
                            let elapsed_s = started.elapsed().as_secs_f64();

                            let report = printer.latest_report();
                            let bed_actual_c = report.fresh_bed_temper(Duration::from_secs(20));
                            let poll_interval = if stage.is_final {
                                Some(Duration::from_secs(5))
                            } else if bed_actual_c.is_none() {
                                Some(Duration::from_secs(10))
                            } else {
                                None
                            };
                            if poll_interval.is_some_and(|iv| last_status_poll.elapsed() >= iv) {
                                let _ = printer.request_status().await;
                                last_status_poll = now;
                            }

                            let mut fresh = Vec::with_capacity(selected_ids.len());
                            let mut missing = Vec::new();
                            for &id in &selected_ids {
                                match latest_temps.get(&id) {
                                    Some(s) if now.duration_since(s.received_at).as_secs_f64() <= profile.stale_seconds => {
                                        fresh.push((id, s.temp_c));
                                    }
                                    _ => missing.push(id),
                                }
                            }
                            let any_stale = !missing.is_empty();
                            if any_stale {
                                continuous_stale_s += dt_s;
                                if continuous_stale_s > stale_abort_limit_s {
                                    return Err(format!(
                                        "Selected tracker(s) {missing:?} remained offline for {continuous_stale_s:.0}s; stopping heat for safety."
                                    ));
                                }
                            } else {
                                continuous_stale_s = 0.0;
                            }
                            let (mean_c, min_c, max_c, ctrl_max_c) = if !any_stale {
                                let sum: f64 = fresh.iter().map(|(_, t)| *t).sum();
                                let mean = sum / fresh.len() as f64;
                                let min = fresh.iter().map(|(_, t)| *t).fold(f64::INFINITY, f64::min);
                                let max = fresh.iter().map(|(_, t)| *t).fold(f64::NEG_INFINITY, f64::max);
                                rate_est.push(elapsed_s, mean);
                                (mean, min, max, max)
                            } else {
                                // Keep fixed-set last known temperatures for display, while passing ONLY live
                                // fresh tracker max to the controller so stale readings cannot trigger pullback.
                                let known: Vec<f64> = selected_ids
                                    .iter()
                                    .filter_map(|id| latest_temps.get(id).map(|s| s.temp_c))
                                    .collect();
                                let mean = known.iter().sum::<f64>() / known.len().max(1) as f64;
                                let min = known.iter().copied().fold(f64::INFINITY, f64::min);
                                let display_max = known.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                                let live_max = fresh
                                    .iter()
                                    .map(|(_, t)| *t)
                                    .fold(0.0_f64, f64::max);
                                (mean, min, display_max, live_max)
                            };

                            let hold_snap = hold.tick(HoldTickInput {
                                dt_s,
                                fresh_temps: &fresh,
                                missing_ids: &missing,
                                measured_rate_c_per_min: rate_est.rate_c_per_minute(),
                                rate_window_span_s: rate_est.span_seconds(),
                                bed_actual_c,
                                bed_cmd_c: ctrl.current_bed_command_c(),
                            });
                            if hold_snap.reset_occurred
                                && let Some(reason) = &hold_snap.reset_reason
                            {
                                self.push_log(LogLevel::Warn, format!("Hold timer reset: {reason}"));
                            }

                            let out = ctrl.step(ControlInput {
                                dt_s,
                                tracker_mean_c: mean_c,
                                tracker_max_c: ctrl_max_c,
                                any_tracker_stale: any_stale,
                                measured_rate_c_per_s: rate_est.rate_c_per_second(),
                                rate_maturity: rate_est.maturity(),
                                bed_actual_c,
                                stage_goal_c: stage.goal_c,
                                stage_span_c: stage.span_c,
                                final_end_temp_c: profile.end_temp_c,
                                is_holding: hold_snap.is_holding_or_grace,
                            });
                            if let Some(cmd) = out.publish_bed_c {
                                printer.set_bed(cmd).await.map_err(|e| e.to_string())?;
                                self.push_log(
                                    LogLevel::Event,
                                    format!(
                                        "Bed setpoint -> {cmd}C (tracker={mean_c:.1}C, ref={:.1}C, rate={}, d_hat={:+.1}C)",
                                        out.reference_temp_c,
                                        rate_est
                                            .rate_c_per_minute()
                                            .map(|r| format!("{r:.2}C/min"))
                                            .unwrap_or_else(|| "warming".to_owned()),
                                        out.ambient_offset_c
                                    ),
                                );
                            }

                            if elapsed_s - last_chart_s >= 5.0 {
                                last_chart_s = elapsed_s;
                                push_chart_point(
                                    &mut chart,
                                    ChartPoint {
                                        elapsed_s,
                                        tracker_mean_c: mean_c,
                                        tracker_min_c: min_c,
                                        tracker_max_c: max_c,
                                        target_temp_c: out.reference_temp_c,
                                        bed_actual_c,
                                        bed_target_c: f64::from(out.bed_command_c),
                                        rate_c_per_min: rate_est.rate_c_per_minute(),
                                    },
                                );
                            }

                            let phase = if hold_snap.is_paused {
                                CalibrationPhase::PausedStale
                            } else if hold_snap.is_holding_or_grace {
                                if stage.is_final {
                                    CalibrationPhase::FinalHold
                                } else {
                                    CalibrationPhase::Holding
                                }
                            } else {
                                CalibrationPhase::Ramping
                            };

                            let eta_s = estimate_remaining_seconds(
                                &steps[step_idx..],
                                mean_c,
                                profile.target_rate_c_per_min,
                                hold_snap.elapsed_s,
                            );
                            let progress = compute_progress_percent(
                                mean0,
                                profile.end_temp_c,
                                mean_c,
                                stage.is_final,
                                hold_snap.elapsed_s,
                                hold_snap.target_s,
                            );

                            self.publish_tracker_table(
                                &latest_temps,
                                Some(&selected_ids),
                                profile.stale_seconds,
                                Some((stage.goal_c, profile.hold_tolerance_c.max(1.0))),
                            );
                            self.update_snapshot(|s| {
                                s.phase = phase;
                                s.elapsed_seconds = elapsed_s;
                                s.eta_seconds = Some(eta_s);
                                s.progress_percent = Some(progress);
                                s.current_step_index = Some((step_idx + 1) as u32);
                                s.total_steps = Some(total_steps);
                                s.stage_target_c = Some(stage.goal_c);
                                s.reference_temp_c = Some(out.reference_temp_c);
                                s.end_temp_c = Some(profile.end_temp_c);
                                s.tracker_mean_c = Some(mean_c);
                                s.tracker_min_c = Some(min_c);
                                s.tracker_max_c = Some(max_c);
                                s.measured_rate_c_per_min = rate_est.rate_c_per_minute();
                                s.target_rate_c_per_min = Some(out.desired_rate_c_per_min);
                                s.ambient_offset_c = Some(out.ambient_offset_c);
                                s.bed_actual_c = bed_actual_c;
                                s.bed_target_c = Some(out.bed_command_c);
                                s.hold_elapsed_seconds = hold_snap.elapsed_s;
                                s.hold_target_seconds = hold_snap.target_s;
                                s.hold_paused = hold_snap.is_paused;
                                s.hold_pause_reason = hold_snap.pause_reason.clone();
                                s.chart = chart.iter().copied().collect();
                                s.message_key = match phase {
                                    CalibrationPhase::PausedStale => "backend.holdPaused".to_owned(),
                                    CalibrationPhase::FinalHold => "backend.finalHold".to_owned(),
                                    CalibrationPhase::Holding => "backend.holding".to_owned(),
                                    _ => "backend.ramping".to_owned(),
                                };
                            });

                            if last_log_at.elapsed() >= Duration::from_secs(15) {
                                last_log_at = now;
                                let bed_str = bed_actual_c
                                    .map(|b| format!("{b:.1}C"))
                                    .unwrap_or_else(|| "-".to_owned());
                                let rate_str = rate_est
                                    .rate_c_per_minute()
                                    .map(|r| format!("{r:.2}C/min"))
                                    .unwrap_or_else(|| "-".to_owned());
                                self.push_log(
                                    LogLevel::Info,
                                    format!(
                                        "target={:.1}C tracker={mean_c:.1}C [{min_c:.1}..{max_c:.1}] rate={rate_str} bed={bed_str}/{}C hold={:.0}/{:.0}s",
                                        stage.goal_c,
                                        out.bed_command_c,
                                        hold_snap.elapsed_s,
                                        hold_snap.target_s
                                    ),
                                );
                            }

                            if hold_snap.is_completed {
                                self.push_log(
                                    LogLevel::Event,
                                    format!("Stage {}/{total_steps} completed.", step_idx + 1),
                                );
                                break;
                            }
                        }
                    }
                }
            }

            if profile.final_tcal_auto_off {
                self.update_snapshot(|s| {
                    s.phase = CalibrationPhase::SendingTcalOff;
                    s.message_key = "backend.sendingTcalOff".to_owned();
                });
                let settings = ReceiverSerialSettings {
                    port: profile.receiver_serial_port.clone(),
                    baud: profile.receiver_serial_baud,
                    command: profile.tcal_off_command.clone(),
                    dry_run: false,
                    ..Default::default()
                };
                let engine = Arc::clone(self);
                let serial_res = tokio::task::spawn_blocking(move || {
                    send_receiver_command(&settings, |line| {
                        engine.push_log(LogLevel::Event, line);
                    })
                })
                .await
                .map_err(|err| format!("serial task failed: {err}"))?;
                if let Err(err) = serial_res {
                    self.update_snapshot(|s| s.tcal_off_failed = true);
                    return Err(err.to_string());
                }
            }

            Ok(())
        }
        .await
        };

        if let Some(csv) = csv_logger.as_mut() {
            let _ = csv.flush();
        }
        self.perform_guaranteed_heat_off(
            &mut printer,
            profile.turn_off_heat_on_finish || cancelled || run_result.is_err(),
        )
        .await;
        printer.close().await;

        run_result?;
        if cancelled {
            Ok(TaskOutcome::Cancelled)
        } else {
            Ok(TaskOutcome::Succeeded {
                message_key: "backend.calibrationDone".to_owned(),
            })
        }
    }

    async fn perform_guaranteed_heat_off<B: BedControl>(
        &self,
        printer: &mut B,
        should_turn_off: bool,
    ) {
        if !should_turn_off {
            return;
        }
        self.push_log(
            LogLevel::Event,
            "Turning printer heat off (M104 S0, M140 S0)...",
        );
        match printer.turn_off_heat().await {
            Ok(true) => {
                self.push_log(LogLevel::Event, "Heat bed OFF confirmed (0C).");
                self.update_snapshot(|s| {
                    s.bed_target_c = Some(0);
                    s.bed_off_confirmed = Some(true);
                });
            }
            Ok(false) => {
                self.push_log(
                    LogLevel::Warn,
                    "Heat-off commands sent, but bed_target_temper=0 was not confirmed in report. Verify directly on the printer screen.",
                );
                self.update_snapshot(|s| {
                    s.bed_target_c = Some(0);
                    s.bed_off_confirmed = Some(false);
                });
            }
            Err(err) => {
                self.push_log(
                    LogLevel::Error,
                    format!(
                        "CRITICAL: Failed to turn off printer heat ({err}). Turn off the heat bed directly on the printer!"
                    ),
                );
                self.update_snapshot(|s| {
                    s.bed_off_confirmed = Some(false);
                });
            }
        }
    }

    fn publish_tracker_table(
        &self,
        latest: &BTreeMap<u8, TempSample>,
        selected_ids: Option<&[u8]>,
        stale_seconds: f64,
        band: Option<(f64, f64)>,
    ) {
        let now = Instant::now();
        let trackers: Vec<TrackerSnapshot> = latest
            .values()
            .map(|s| {
                let age = now.duration_since(s.received_at).as_secs_f64();
                let selected = selected_ids.is_none_or(|ids| ids.contains(&s.tracker_id));
                let in_band = band.is_none_or(|(goal, tol)| (s.temp_c - goal).abs() <= tol);
                TrackerSnapshot {
                    tracker_id: s.tracker_id,
                    temp_c: s.temp_c,
                    packet_type: s.packet_type,
                    rssi: s.rssi,
                    age_seconds: age,
                    stale: age > stale_seconds,
                    selected,
                    in_band,
                }
            })
            .collect();
        self.update_snapshot(|s| {
            s.trackers = trackers;
        });
    }
}

#[derive(Debug)]
enum TaskOutcome {
    Succeeded { message_key: String },
    Cancelled,
}

#[derive(Debug, Clone, Copy)]
struct StageSpec {
    goal_c: f64,
    span_c: f64,
    hold_seconds: u32,
    is_final: bool,
}

fn build_stage_plan(profile: &CalibrationProfile, initial_mean_c: f64) -> Vec<StageSpec> {
    let actual_start = profile
        .start_temp_c
        .max(initial_mean_c.ceil())
        .min(profile.end_temp_c);
    match profile.mode {
        CalibrationMode::SmoothRamp => vec![StageSpec {
            goal_c: profile.end_temp_c,
            span_c: (profile.end_temp_c - initial_mean_c).max(1.0),
            hold_seconds: profile.final_hold_seconds,
            is_final: true,
        }],
        CalibrationMode::StepHold => {
            let mut stages = Vec::new();
            let step = profile.step_temp_c.max(0.5);
            let mut goal = actual_start;
            let mut prev = initial_mean_c;
            while goal + 1e-6 < profile.end_temp_c {
                stages.push(StageSpec {
                    goal_c: goal,
                    span_c: (goal - prev).abs().max(step),
                    hold_seconds: profile.step_hold_seconds,
                    is_final: false,
                });
                prev = goal;
                goal = (goal + step).min(profile.end_temp_c);
            }
            stages.push(StageSpec {
                goal_c: profile.end_temp_c,
                span_c: (profile.end_temp_c - prev).abs().max(step),
                hold_seconds: profile.final_hold_seconds,
                is_final: true,
            });
            stages
        }
    }
}

fn build_hold_criteria(
    profile: &CalibrationProfile,
    stage: &StageSpec,
    tracker_count: usize,
) -> HoldCriteria {
    let spread_margin = if tracker_count > 1 {
        profile.hold_tolerance_c.max(1.5)
    } else {
        profile.hold_tolerance_c
    };
    if stage.is_final {
        HoldCriteria {
            mean_min_c: profile
                .final_tracker_min_c
                .min(stage.goal_c - profile.hold_tolerance_c),
            mean_max_c: stage.goal_c + profile.hold_tolerance_c.max(0.5),
            tracker_min_c: profile.final_tracker_min_c,
            tracker_max_c: stage.goal_c + 1.0,
            exit_hysteresis_c: 0.5,
            entry_max_abs_rate_c_per_min: Some(1.2),
            exit_max_abs_rate_c_per_min: Some(1.8),
            min_rate_window_s: 45.0,
            bed_tracking_tolerance_c: Some(profile.final_bed_tracking_tolerance_c),
            min_bed_temp_c: profile.final_bed_min_override_c,
            target_hold_s: f64::from(stage.hold_seconds),
            stale_reset_s: profile.stale_reset_seconds,
            max_total_pause_s: (profile.stale_reset_seconds * 3.0).max(60.0),
            out_of_band_grace_s: 5.0,
        }
    } else {
        HoldCriteria {
            mean_min_c: stage.goal_c - profile.hold_tolerance_c,
            mean_max_c: stage.goal_c + profile.hold_tolerance_c,
            tracker_min_c: stage.goal_c - spread_margin,
            tracker_max_c: (stage.goal_c + spread_margin).min(profile.end_temp_c + 0.5),
            exit_hysteresis_c: 0.5,
            entry_max_abs_rate_c_per_min: Some(1.2),
            exit_max_abs_rate_c_per_min: Some(1.8),
            min_rate_window_s: 45.0,
            bed_tracking_tolerance_c: None,
            min_bed_temp_c: None,
            target_hold_s: f64::from(stage.hold_seconds),
            stale_reset_s: profile.stale_reset_seconds,
            max_total_pause_s: (profile.stale_reset_seconds * 3.0).max(60.0),
            out_of_band_grace_s: 5.0,
        }
    }
}

fn estimate_remaining_seconds(
    remaining_stages: &[StageSpec],
    current_temp_c: f64,
    rate_c_per_min: f64,
    current_hold_elapsed_s: f64,
) -> f64 {
    let Some(first) = remaining_stages.first() else {
        return 0.0;
    };
    let rate_s = (rate_c_per_min / 60.0).max(1e-4);
    let mut total = ((first.goal_c - current_temp_c).max(0.0) / rate_s)
        + (f64::from(first.hold_seconds) - current_hold_elapsed_s).max(0.0);
    let mut prev = first.goal_c;
    for stage in &remaining_stages[1..] {
        total += (stage.goal_c - prev).max(0.0) / rate_s + f64::from(stage.hold_seconds);
        prev = stage.goal_c;
    }
    total.max(0.0)
}

fn compute_progress_percent(
    start_c: f64,
    end_c: f64,
    current_c: f64,
    in_final_stage: bool,
    hold_elapsed_s: f64,
    hold_target_s: f64,
) -> f64 {
    let span = (end_c - start_c).max(0.5);
    let temp_frac = ((current_c - start_c) / span).clamp(0.0, 1.0);
    if in_final_stage && hold_target_s > 0.0 {
        let hold_frac = (hold_elapsed_s / hold_target_s).clamp(0.0, 1.0);
        (temp_frac * 85.0 + hold_frac * 15.0).clamp(0.0, 99.5)
    } else {
        (temp_frac * 85.0).clamp(0.0, 85.0)
    }
}

fn push_chart_point(chart: &mut VecDeque<ChartPoint>, point: ChartPoint) {
    if chart.len() >= MAX_CHART_POINTS {
        chart.pop_front();
    }
    chart.push_back(point);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bambu::{BambuMqttError, BedReport};

    #[tokio::test]
    async fn simulated_calibration_can_stop_and_confirms_bed_off() {
        let dir = tempfile::tempdir().expect("tempdir");
        let engine = CalibratorEngine::new(dir.path().join("slime-bed-cal.toml"));
        let req = StartRunRequest {
            action: RunAction::Calibrate,
            printer_selector: None,
            dry_run: true,
            read_seconds: 5.0,
            set_bed_temp_c: None,
            profile: CalibrationProfile::default(),
        };
        engine.start(req).expect("start");
        tokio::time::sleep(Duration::from_millis(600)).await;
        engine.stop().expect("stop");
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            let snap = engine.snapshot();
            if snap.status == RunStatus::Cancelled {
                assert_eq!(snap.bed_off_confirmed, Some(true));
                assert_eq!(snap.bed_target_c, Some(0));
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("simulation did not transition to cancelled in time");
    }

    #[tokio::test]
    async fn simulated_calibration_completes_smooth_ramp_with_chart_points() {
        let dir = tempfile::tempdir().expect("tempdir");
        let engine = CalibratorEngine::new(dir.path().join("slime-bed-cal.toml"));
        let profile = CalibrationProfile {
            start_temp_c: 25.0,
            end_temp_c: 32.0,
            final_tracker_min_c: 30.5,
            final_hold_seconds: 60,
            sim_ambient_c: 20.0,
            ..Default::default()
        };
        let req = StartRunRequest {
            action: RunAction::Calibrate,
            printer_selector: None,
            dry_run: true,
            read_seconds: 5.0,
            set_bed_temp_c: None,
            profile,
        };
        engine.start(req).expect("start");
        let deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < deadline {
            let snap = engine.snapshot();
            if snap.status == RunStatus::Succeeded {
                assert_eq!(snap.bed_off_confirmed, Some(true));
                assert!(!snap.chart.is_empty());
                assert!(!snap.trackers.is_empty());
                return;
            }
            assert_ne!(
                snap.status,
                RunStatus::Failed,
                "unexpected failure: {:?}",
                snap.message_detail
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!(
            "simulated calibration timed out: {:?}",
            engine.snapshot().phase
        );
    }

    struct FailingCleanupBed {
        calls: Vec<String>,
        fail_bed_off: bool,
    }

    impl BedControl for FailingCleanupBed {
        async fn connect(&mut self) -> Result<(), BambuMqttError> {
            Ok(())
        }
        async fn set_nozzle(&mut self, temp_c: i32) -> Result<(), BambuMqttError> {
            self.calls.push(format!("nozzle:{temp_c}"));
            Ok(())
        }
        async fn set_bed(&mut self, temp_c: i32) -> Result<(), BambuMqttError> {
            self.calls.push(format!("bed:{temp_c}"));
            Ok(())
        }
        async fn request_status(&mut self) -> Result<(), BambuMqttError> {
            Ok(())
        }
        fn latest_report(&self) -> BedReport {
            BedReport::default()
        }
        async fn turn_off_heat(&mut self) -> Result<bool, BambuMqttError> {
            self.calls.push("turn_off_heat".to_owned());
            if self.fail_bed_off {
                Err(BambuMqttError {
                    action: "turn off heat".to_owned(),
                    reason: "broker disconnected".to_owned(),
                })
            } else {
                Ok(true)
            }
        }
        async fn close(&mut self) {
            self.calls.push("close".to_owned());
        }
    }

    #[tokio::test]
    async fn heat_off_failure_marks_bed_off_unconfirmed() {
        let dir = tempfile::tempdir().expect("tempdir");
        let engine = CalibratorEngine::new(dir.path().join("slime-bed-cal.toml"));
        let mut bed = FailingCleanupBed {
            calls: Vec::new(),
            fail_bed_off: true,
        };
        engine.perform_guaranteed_heat_off(&mut bed, true).await;
        assert_eq!(bed.calls, vec!["turn_off_heat"]);
        assert_eq!(engine.snapshot().bed_off_confirmed, Some(false));
    }
}

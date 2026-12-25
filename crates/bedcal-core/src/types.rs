//! Shared domain types for calibration profiles, telemetry snapshots, and run states.

use serde::{Deserialize, Serialize};

use crate::bambu::{MAX_BED_TEMP_C, MIN_BED_TEMP_C};
use crate::hid::HidSelector;
use crate::serial::{DEFAULT_RECEIVER_BAUD, TCAL_AUTO_OFF_COMMAND};

pub const DEFAULT_START_TEMP_C: f64 = 25.0;
/// Default end temperature sits at 44.5 C because SlimeNRF T-Cal default bins cover [10, 45) C
/// (`TEMP_TO_IDX(45.0) >= TCAL_BUFFER_SIZE` is discarded by firmware).
pub const DEFAULT_END_TEMP_C: f64 = 44.5;
pub const DEFAULT_TARGET_RATE_C_PER_MIN: f64 = 0.5;
pub const DEFAULT_STEP_TEMP_C: f64 = 2.0;
pub const DEFAULT_STEP_HOLD_SECONDS: u32 = 120;
pub const DEFAULT_FINAL_HOLD_SECONDS: u32 = 180;
pub const DEFAULT_HOLD_TOLERANCE_C: f64 = 0.5;
pub const DEFAULT_FINAL_TRACKER_MIN_C: f64 = 43.0;
pub const DEFAULT_BED_TRACKING_TOLERANCE_C: f64 = 1.0;
pub const DEFAULT_MAX_BED_CAP_C: i32 = 60;
pub const DEFAULT_DISCOVER_SECONDS: f64 = 5.0;
pub const DEFAULT_STALE_SECONDS: f64 = 6.0;
pub const DEFAULT_STALE_RESET_SECONDS: f64 = 20.0;

/// Calibration trajectory mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CalibrationMode {
    /// Continuous rate-controlled ramp to `end_temp_c`, followed by an accurate final hold.
    #[default]
    SmoothRamp,
    /// Discrete temperature plateaus spaced by `step_temp_c`, holding accurately at each plateau.
    StepHold,
}

/// Hardware or simulation action executable by the session runner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RunAction {
    PrinterStatus,
    ReadTemp,
    Calibrate,
    SetBed,
    Ramp,
    SendTcalOff,
}

/// Top-level lifecycle state of the active or most recent task.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RunStatus {
    #[default]
    Idle,
    Running,
    Stopping,
    Succeeded,
    Failed,
    Cancelled,
}

/// Fine-grained phase inside an active calibration run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CalibrationPhase {
    #[default]
    Idle,
    Discovering,
    Connecting,
    Ramping,
    Holding,
    PausedStale,
    FinalHold,
    SendingTcalOff,
    CoolingDown,
    Completed,
    Stopped,
    Failed,
}

impl CalibrationPhase {
    #[must_use]
    pub const fn as_csv_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Discovering => "discovering",
            Self::Connecting => "connecting",
            Self::Ramping => "ramping",
            Self::Holding => "holding",
            Self::PausedStale => "paused_stale",
            Self::FinalHold => "final_hold",
            Self::SendingTcalOff => "sending_tcal_off",
            Self::CoolingDown => "cooling_down",
            Self::Completed => "completed",
            Self::Stopped => "stopped",
            Self::Failed => "failed",
        }
    }
}

/// Complete user-configurable calibration parameters shared by Native Desktop, Web, and CLI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalibrationProfile {
    #[serde(default)]
    pub mode: CalibrationMode,
    #[serde(default = "default_start_temp")]
    pub start_temp_c: f64,
    #[serde(default = "default_end_temp")]
    pub end_temp_c: f64,
    #[serde(default = "default_target_rate")]
    pub target_rate_c_per_min: f64,
    #[serde(default = "default_max_bed_temp")]
    pub max_bed_temp_c: i32,
    #[serde(default = "default_step_temp")]
    pub step_temp_c: f64,
    #[serde(default = "default_step_hold")]
    pub step_hold_seconds: u32,
    #[serde(default = "default_hold_tolerance")]
    pub hold_tolerance_c: f64,
    #[serde(default = "default_final_hold")]
    pub final_hold_seconds: u32,
    #[serde(default = "default_final_tracker_min")]
    pub final_tracker_min_c: f64,
    /// Allowed `|bed_temper - bed_cmd_c|` deviation during FinalHold bed-tracking check.
    #[serde(default = "default_bed_tracking_tol")]
    pub final_bed_tracking_tolerance_c: f64,
    /// Optional legacy floor on physical bed temperature (left unset by default so warm chambers never deadlock).
    #[serde(default)]
    pub final_bed_min_override_c: Option<f64>,
    #[serde(default = "default_true")]
    pub final_tcal_auto_off: bool,
    #[serde(default = "default_tcal_cmd")]
    pub tcal_off_command: String,
    #[serde(default)]
    pub receiver_serial_port: String,
    #[serde(default = "default_baud")]
    pub receiver_serial_baud: u32,
    #[serde(default = "default_tracker_ids")]
    pub tracker_ids: String,
    #[serde(default = "default_discover_s")]
    pub discover_seconds: f64,
    #[serde(default = "default_stale_s")]
    pub stale_seconds: f64,
    #[serde(default = "default_stale_reset_s")]
    pub stale_reset_seconds: f64,
    #[serde(default)]
    pub csv_path: Option<String>,
    #[serde(default = "default_true")]
    pub turn_off_heat_on_finish: bool,
    #[serde(default)]
    pub hid_selector: HidSelector,
    /// Simulated ambient temperature used only when running in Simulation mode.
    #[serde(default = "default_sim_ambient")]
    pub sim_ambient_c: f64,
}

impl Default for CalibrationProfile {
    fn default() -> Self {
        Self {
            mode: CalibrationMode::SmoothRamp,
            start_temp_c: DEFAULT_START_TEMP_C,
            end_temp_c: DEFAULT_END_TEMP_C,
            target_rate_c_per_min: DEFAULT_TARGET_RATE_C_PER_MIN,
            max_bed_temp_c: DEFAULT_MAX_BED_CAP_C,
            step_temp_c: DEFAULT_STEP_TEMP_C,
            step_hold_seconds: DEFAULT_STEP_HOLD_SECONDS,
            hold_tolerance_c: DEFAULT_HOLD_TOLERANCE_C,
            final_hold_seconds: DEFAULT_FINAL_HOLD_SECONDS,
            final_tracker_min_c: DEFAULT_FINAL_TRACKER_MIN_C,
            final_bed_tracking_tolerance_c: DEFAULT_BED_TRACKING_TOLERANCE_C,
            final_bed_min_override_c: None,
            final_tcal_auto_off: true,
            tcal_off_command: TCAL_AUTO_OFF_COMMAND.to_owned(),
            receiver_serial_port: String::new(),
            receiver_serial_baud: DEFAULT_RECEIVER_BAUD,
            tracker_ids: "all".to_owned(),
            discover_seconds: DEFAULT_DISCOVER_SECONDS,
            stale_seconds: DEFAULT_STALE_SECONDS,
            stale_reset_seconds: DEFAULT_STALE_RESET_SECONDS,
            csv_path: None,
            turn_off_heat_on_finish: true,
            hid_selector: HidSelector::default(),
            sim_ambient_c: 22.0,
        }
    }
}

impl CalibrationProfile {
    /// Validates user-supplied parameters at system boundaries.
    pub fn validate(&self) -> Result<(), String> {
        let min_bed = f64::from(MIN_BED_TEMP_C);
        let max_bed = f64::from(MAX_BED_TEMP_C);
        if !self.start_temp_c.is_finite()
            || self.start_temp_c < min_bed
            || self.start_temp_c > max_bed
        {
            return Err(format!(
                "start temperature must be between {MIN_BED_TEMP_C} and {MAX_BED_TEMP_C} C"
            ));
        }
        if !self.end_temp_c.is_finite() || self.end_temp_c < min_bed || self.end_temp_c > max_bed {
            return Err(format!(
                "end temperature must be between {MIN_BED_TEMP_C} and {MAX_BED_TEMP_C} C"
            ));
        }
        if self.start_temp_c > self.end_temp_c {
            return Err("end temperature cannot be lower than start temperature".to_owned());
        }
        if !self.target_rate_c_per_min.is_finite()
            || self.target_rate_c_per_min < 0.1
            || self.target_rate_c_per_min > 2.0
        {
            return Err("target heating rate must be between 0.1 and 2.0 C/min".to_owned());
        }
        if f64::from(self.max_bed_temp_c) < self.end_temp_c || self.max_bed_temp_c > MAX_BED_TEMP_C
        {
            return Err(format!(
                "max bed temperature must be between {:.1} and {MAX_BED_TEMP_C} C",
                self.end_temp_c
            ));
        }
        if !self.step_temp_c.is_finite() || self.step_temp_c < 0.5 || self.step_temp_c > 20.0 {
            return Err("step size must be between 0.5 and 20.0 C".to_owned());
        }
        if !self.hold_tolerance_c.is_finite()
            || self.hold_tolerance_c < 0.25
            || self.hold_tolerance_c > 5.0
        {
            return Err("hold tolerance must be between 0.25 and 5.0 C".to_owned());
        }
        if !self.final_tracker_min_c.is_finite()
            || self.final_tracker_min_c < 0.0
            || self.final_tracker_min_c > self.end_temp_c
        {
            return Err(format!(
                "final tracker minimum must be between 0 and {:.1} C",
                self.end_temp_c
            ));
        }
        if !self.final_bed_tracking_tolerance_c.is_finite()
            || self.final_bed_tracking_tolerance_c < 0.2
            || self.final_bed_tracking_tolerance_c > 10.0
        {
            return Err("bed tracking tolerance must be between 0.2 and 10.0 C".to_owned());
        }
        if !self.discover_seconds.is_finite()
            || self.discover_seconds < 0.2
            || self.discover_seconds > 60.0
        {
            return Err("discovery time must be between 0.2 and 60 seconds".to_owned());
        }
        if !self.stale_seconds.is_finite()
            || !self.stale_reset_seconds.is_finite()
            || self.stale_seconds < 1.0
            || self.stale_seconds > 300.0
            || self.stale_reset_seconds < self.stale_seconds
            || self.stale_reset_seconds > 600.0
        {
            return Err("stale reset threshold must be >= stale timeout (1..300s)".to_owned());
        }
        if let Some(bed_min) = self.final_bed_min_override_c
            && (!bed_min.is_finite() || bed_min < min_bed || bed_min > max_bed)
        {
            return Err(format!(
                "final bed min override must be between {MIN_BED_TEMP_C} and {MAX_BED_TEMP_C} C"
            ));
        }
        if !self.sim_ambient_c.is_finite()
            || self.sim_ambient_c < -10.0
            || self.sim_ambient_c > 50.0
        {
            return Err("simulated ambient temperature must be between -10 and 50 C".to_owned());
        }
        if self.receiver_serial_baud == 1200 {
            return Err("1200 baud is forbidden because it triggers receiver USB DFU".to_owned());
        }
        let _ = parse_tracker_ids(&self.tracker_ids)?;
        Ok(())
    }
}

/// Parses `"all"` / empty string into `None`, or a comma-separated list of tracker IDs.
pub fn parse_tracker_ids(raw: &str) -> Result<Option<Vec<u8>>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("all") {
        return Ok(None);
    }
    let mut ids = Vec::new();
    for part in trimmed.split(',') {
        let token = part.trim();
        if token.is_empty() {
            continue;
        }
        let id = token
            .parse::<u8>()
            .map_err(|_| format!("tracker ID '{token}' must be an integer between 0 and 255"))?;
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids.sort_unstable();
    if ids.is_empty() {
        return Ok(None);
    }
    Ok(Some(ids))
}

/// Live telemetry for one tracker displayed in the UI tracker grid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackerSnapshot {
    pub tracker_id: u8,
    pub temp_c: f64,
    pub packet_type: u8,
    pub rssi: u8,
    pub age_seconds: f64,
    pub stale: bool,
    pub selected: bool,
    pub in_band: bool,
}

/// One chart sample pushed to the live thermal plot.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartPoint {
    pub elapsed_s: f64,
    pub tracker_mean_c: f64,
    pub tracker_min_c: f64,
    pub tracker_max_c: f64,
    pub target_temp_c: f64,
    pub bed_actual_c: Option<f64>,
    pub bed_target_c: f64,
    pub rate_c_per_min: Option<f64>,
}

/// One timestamped, level-tagged log entry for the virtualized console.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub seq: u64,
    pub time: String,
    pub level: LogLevel,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LogLevel {
    Info,
    Event,
    Warn,
    Error,
}

/// Complete immutable run snapshot streamed to NSH desktop and Web UIs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunSnapshot {
    pub status: RunStatus,
    pub action: Option<RunAction>,
    pub phase: CalibrationPhase,
    pub dry_run: bool,
    pub message_key: String,
    pub message_detail: Option<String>,
    pub elapsed_seconds: f64,
    pub eta_seconds: Option<f64>,
    pub progress_percent: Option<f64>,
    pub current_step_index: Option<u32>,
    pub total_steps: Option<u32>,
    pub stage_target_c: Option<f64>,
    pub reference_temp_c: Option<f64>,
    pub end_temp_c: Option<f64>,
    pub tracker_mean_c: Option<f64>,
    pub tracker_min_c: Option<f64>,
    pub tracker_max_c: Option<f64>,
    pub measured_rate_c_per_min: Option<f64>,
    pub target_rate_c_per_min: Option<f64>,
    pub ambient_offset_c: Option<f64>,
    pub bed_actual_c: Option<f64>,
    pub bed_target_c: Option<i32>,
    pub hold_elapsed_seconds: f64,
    pub hold_target_seconds: f64,
    pub hold_paused: bool,
    pub hold_pause_reason: Option<String>,
    pub bed_off_confirmed: Option<bool>,
    pub tcal_off_failed: bool,
    pub trackers: Vec<TrackerSnapshot>,
    pub chart: Vec<ChartPoint>,
    pub logs: Vec<LogEntry>,
}

impl Default for RunSnapshot {
    fn default() -> Self {
        Self {
            status: RunStatus::Idle,
            action: None,
            phase: CalibrationPhase::Idle,
            dry_run: false,
            message_key: "status.ready".to_owned(),
            message_detail: None,
            elapsed_seconds: 0.0,
            eta_seconds: None,
            progress_percent: None,
            current_step_index: None,
            total_steps: None,
            stage_target_c: None,
            reference_temp_c: None,
            end_temp_c: None,
            tracker_mean_c: None,
            tracker_min_c: None,
            tracker_max_c: None,
            measured_rate_c_per_min: None,
            target_rate_c_per_min: None,
            ambient_offset_c: None,
            bed_actual_c: None,
            bed_target_c: None,
            hold_elapsed_seconds: 0.0,
            hold_target_seconds: 0.0,
            hold_paused: false,
            hold_pause_reason: None,
            bed_off_confirmed: None,
            tcal_off_failed: false,
            trackers: Vec::new(),
            chart: Vec::new(),
            logs: Vec::new(),
        }
    }
}

/// Start request sent from UI or HTTP client to begin a hardware or simulation run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartRunRequest {
    pub action: RunAction,
    pub printer_selector: Option<String>,
    #[serde(default)]
    pub dry_run: bool,
    #[serde(default = "default_read_seconds")]
    pub read_seconds: f64,
    #[serde(default)]
    pub set_bed_temp_c: Option<i32>,
    #[serde(default)]
    pub profile: CalibrationProfile,
}

const fn default_start_temp() -> f64 {
    DEFAULT_START_TEMP_C
}
const fn default_end_temp() -> f64 {
    DEFAULT_END_TEMP_C
}
const fn default_target_rate() -> f64 {
    DEFAULT_TARGET_RATE_C_PER_MIN
}
const fn default_max_bed_temp() -> i32 {
    DEFAULT_MAX_BED_CAP_C
}
const fn default_step_temp() -> f64 {
    DEFAULT_STEP_TEMP_C
}
const fn default_step_hold() -> u32 {
    DEFAULT_STEP_HOLD_SECONDS
}
const fn default_hold_tolerance() -> f64 {
    DEFAULT_HOLD_TOLERANCE_C
}
const fn default_final_hold() -> u32 {
    DEFAULT_FINAL_HOLD_SECONDS
}
const fn default_final_tracker_min() -> f64 {
    DEFAULT_FINAL_TRACKER_MIN_C
}
const fn default_bed_tracking_tol() -> f64 {
    DEFAULT_BED_TRACKING_TOLERANCE_C
}
const fn default_true() -> bool {
    true
}
fn default_tcal_cmd() -> String {
    TCAL_AUTO_OFF_COMMAND.to_owned()
}
const fn default_baud() -> u32 {
    DEFAULT_RECEIVER_BAUD
}
fn default_tracker_ids() -> String {
    "all".to_owned()
}
const fn default_discover_s() -> f64 {
    DEFAULT_DISCOVER_SECONDS
}
const fn default_stale_s() -> f64 {
    DEFAULT_STALE_SECONDS
}
const fn default_stale_reset_s() -> f64 {
    DEFAULT_STALE_RESET_SECONDS
}
const fn default_sim_ambient() -> f64 {
    22.0
}
const fn default_read_seconds() -> f64 {
    10.0
}

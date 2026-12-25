//! Hysteresis-protected, spatial-spread-safe, RF-dropout-tolerant hold timer state machine.

use serde::{Deserialize, Serialize};

/// Why a hold is waiting, paused, or in out-of-band grace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HoldWaitReason {
    MissingTrackers(Vec<u8>),
    MeanOutOfBand,
    TrackersCold(Vec<u8>),
    TrackersHot(Vec<u8>),
    RateTooFast,
    BedNotTracking,
}

/// Criteria governing entry into, retention within, and completion of a temperature hold.
#[derive(Debug, Clone, PartialEq)]
pub struct HoldCriteria {
    /// Entry band for the selected tracker mean (`T_ctrl`) (C).
    pub mean_min_c: f64,
    pub mean_max_c: f64,
    /// Per-tracker bounds accommodating real spatial spread across a heat bed (C).
    pub tracker_min_c: f64,
    pub tracker_max_c: f64,
    /// Schmitt-trigger widening applied to temperature bounds once actively holding (typically 0.5 C = 1 HID LSB).
    pub exit_hysteresis_c: f64,
    /// Entry ceiling on `|dT/dt|` in `C/min` (enforced once OLS window is mature).
    pub entry_max_abs_rate_c_per_min: Option<f64>,
    /// Higher exit ceiling on `|dT/dt|` in `C/min` once holding (Schmitt hysteresis against OLS inertia).
    pub exit_max_abs_rate_c_per_min: Option<f64>,
    /// Minimum OLS window span (seconds) required before enforcing rate gates.
    pub min_rate_window_s: f64,
    /// Optional closed-loop bed tracking tolerance `|bed_actual - bed_cmd| <= tol` (C).
    pub bed_tracking_tolerance_c: Option<f64>,
    /// Optional explicit legacy floor on physical bed temperature (C).
    pub min_bed_temp_c: Option<f64>,
    /// Required cumulative verified dwell time (seconds).
    pub target_hold_s: f64,
    /// Maximum single continuous RF dropout before resetting hold progress (seconds).
    pub stale_reset_s: f64,
    /// Maximum cumulative paused/grace seconds allowed before resetting a flapping hold.
    pub max_total_pause_s: f64,
    /// Maximum continuous excursion outside the widened exit band before resetting (seconds).
    pub out_of_band_grace_s: f64,
}

/// Hold timer state machine with hysteresis and RF-dropout pause support.
#[derive(Debug, Clone, PartialEq)]
pub enum HoldState {
    Waiting {
        reason: HoldWaitReason,
    },
    Holding {
        elapsed_s: f64,
        total_pause_s: f64,
    },
    PausedStale {
        elapsed_s: f64,
        pause_s: f64,
        total_pause_s: f64,
        missing_ids: Vec<u8>,
    },
    OutOfBandGrace {
        elapsed_s: f64,
        grace_s: f64,
        total_pause_s: f64,
        reason: HoldWaitReason,
    },
    Completed {
        elapsed_s: f64,
    },
}

/// Inputs evaluated on one 1 Hz hold tick.
#[derive(Debug, Clone, Copy)]
pub struct HoldTickInput<'a> {
    pub dt_s: f64,
    pub fresh_temps: &'a [(u8, f64)],
    pub missing_ids: &'a [u8],
    pub measured_rate_c_per_min: Option<f64>,
    pub rate_window_span_s: f64,
    pub bed_actual_c: Option<f64>,
    pub bed_cmd_c: i32,
}

/// Summary snapshot emitted after each hold evaluation.
#[derive(Debug, Clone, PartialEq)]
pub struct HoldSnapshot {
    pub state: HoldState,
    pub elapsed_s: f64,
    pub target_s: f64,
    pub is_completed: bool,
    pub is_holding_or_grace: bool,
    pub is_paused: bool,
    pub pause_reason: Option<String>,
    pub reset_occurred: bool,
    pub reset_reason: Option<String>,
}

/// Tracks verified soak time at a target plateau.
#[derive(Debug, Clone)]
pub struct HoldTracker {
    criteria: HoldCriteria,
    state: HoldState,
}

impl HoldTracker {
    #[must_use]
    pub fn new(criteria: HoldCriteria) -> Self {
        Self {
            criteria,
            state: HoldState::Waiting {
                reason: HoldWaitReason::TrackersCold(Vec::new()),
            },
        }
    }

    /// Evaluates one monotonic tick `input.dt_s`.
    pub fn tick(&mut self, input: HoldTickInput<'_>) -> HoldSnapshot {
        let dt_s = input.dt_s.max(0.0);
        if matches!(self.state, HoldState::Completed { .. }) {
            return self.snapshot(false, None);
        }

        let mut reset_occurred = false;
        let mut reset_reason = None;

        let check_all = |hyst: f64, rate_limit: Option<f64>| -> Result<(), HoldWaitReason> {
            if !input.missing_ids.is_empty() || input.fresh_temps.is_empty() {
                return Err(HoldWaitReason::MissingTrackers(input.missing_ids.to_vec()));
            }
            let mean_c = input.fresh_temps.iter().map(|(_, t)| *t).sum::<f64>()
                / input.fresh_temps.len() as f64;
            if mean_c < self.criteria.mean_min_c - hyst || mean_c > self.criteria.mean_max_c + hyst
            {
                return Err(HoldWaitReason::MeanOutOfBand);
            }
            let cold: Vec<u8> = input
                .fresh_temps
                .iter()
                .filter_map(|&(id, t)| (t < self.criteria.tracker_min_c - hyst).then_some(id))
                .collect();
            if !cold.is_empty() {
                return Err(HoldWaitReason::TrackersCold(cold));
            }
            let hot: Vec<u8> = input
                .fresh_temps
                .iter()
                .filter_map(|&(id, t)| (t > self.criteria.tracker_max_c + hyst).then_some(id))
                .collect();
            if !hot.is_empty() {
                return Err(HoldWaitReason::TrackersHot(hot));
            }
            if let Some(tol) = self.criteria.bed_tracking_tolerance_c
                && let Some(actual) = input.bed_actual_c
                && f64::from(input.bed_cmd_c) - actual > tol + hyst
            {
                return Err(HoldWaitReason::BedNotTracking);
            }
            if let Some(floor) = self.criteria.min_bed_temp_c {
                match input.bed_actual_c {
                    Some(actual) if actual >= floor - hyst => {}
                    _ => return Err(HoldWaitReason::BedNotTracking),
                }
            }
            if let (Some(limit), Some(rate)) = (rate_limit, input.measured_rate_c_per_min)
                && input.rate_window_span_s >= self.criteria.min_rate_window_s
                && rate.abs() > limit
            {
                return Err(HoldWaitReason::RateTooFast);
            }
            Ok(())
        };

        let next_state = match self.state.clone() {
            HoldState::Completed { elapsed_s } => HoldState::Completed { elapsed_s },
            HoldState::Waiting { .. } => {
                match check_all(0.0, self.criteria.entry_max_abs_rate_c_per_min) {
                    Ok(()) => {
                        let elapsed_s = dt_s;
                        if elapsed_s >= self.criteria.target_hold_s {
                            HoldState::Completed {
                                elapsed_s: self.criteria.target_hold_s,
                            }
                        } else {
                            HoldState::Holding {
                                elapsed_s,
                                total_pause_s: 0.0,
                            }
                        }
                    }
                    Err(reason) => HoldState::Waiting { reason },
                }
            }
            HoldState::Holding {
                elapsed_s,
                total_pause_s,
            } => match check_all(
                self.criteria.exit_hysteresis_c,
                self.criteria.exit_max_abs_rate_c_per_min,
            ) {
                Ok(()) => {
                    let next_elapsed = elapsed_s + dt_s;
                    if next_elapsed >= self.criteria.target_hold_s {
                        HoldState::Completed {
                            elapsed_s: self.criteria.target_hold_s,
                        }
                    } else {
                        HoldState::Holding {
                            elapsed_s: next_elapsed,
                            total_pause_s,
                        }
                    }
                }
                Err(HoldWaitReason::MissingTrackers(ids)) => {
                    let next_total = total_pause_s + dt_s;
                    if dt_s > self.criteria.stale_reset_s
                        || next_total > self.criteria.max_total_pause_s
                    {
                        reset_occurred = true;
                        reset_reason = Some(format!("trackers {ids:?} stale too long"));
                        HoldState::Waiting {
                            reason: HoldWaitReason::MissingTrackers(ids),
                        }
                    } else {
                        HoldState::PausedStale {
                            elapsed_s,
                            pause_s: dt_s,
                            total_pause_s: next_total,
                            missing_ids: ids,
                        }
                    }
                }
                Err(reason) => {
                    let next_total = total_pause_s + dt_s;
                    if dt_s > self.criteria.out_of_band_grace_s
                        || next_total > self.criteria.max_total_pause_s
                    {
                        reset_occurred = true;
                        reset_reason = Some(format_reason(&reason));
                        HoldState::Waiting { reason }
                    } else {
                        HoldState::OutOfBandGrace {
                            elapsed_s,
                            grace_s: dt_s,
                            total_pause_s: next_total,
                            reason,
                        }
                    }
                }
            },
            HoldState::PausedStale {
                elapsed_s,
                pause_s,
                total_pause_s,
                ..
            } => match check_all(
                self.criteria.exit_hysteresis_c,
                self.criteria.exit_max_abs_rate_c_per_min,
            ) {
                Ok(()) => {
                    let next_elapsed = elapsed_s + dt_s;
                    if next_elapsed >= self.criteria.target_hold_s {
                        HoldState::Completed {
                            elapsed_s: self.criteria.target_hold_s,
                        }
                    } else {
                        HoldState::Holding {
                            elapsed_s: next_elapsed,
                            total_pause_s,
                        }
                    }
                }
                Err(HoldWaitReason::MissingTrackers(ids)) => {
                    let next_pause = pause_s + dt_s;
                    let next_total = total_pause_s + dt_s;
                    if next_pause > self.criteria.stale_reset_s
                        || next_total > self.criteria.max_total_pause_s
                    {
                        reset_occurred = true;
                        reset_reason =
                            Some(format!("trackers {ids:?} offline beyond grace window"));
                        HoldState::Waiting {
                            reason: HoldWaitReason::MissingTrackers(ids),
                        }
                    } else {
                        HoldState::PausedStale {
                            elapsed_s,
                            pause_s: next_pause,
                            total_pause_s: next_total,
                            missing_ids: ids,
                        }
                    }
                }
                Err(reason) => {
                    reset_occurred = true;
                    reset_reason = Some(format_reason(&reason));
                    HoldState::Waiting { reason }
                }
            },
            HoldState::OutOfBandGrace {
                elapsed_s,
                grace_s,
                total_pause_s,
                ..
            } => match check_all(
                self.criteria.exit_hysteresis_c,
                self.criteria.exit_max_abs_rate_c_per_min,
            ) {
                Ok(()) => {
                    let next_elapsed = elapsed_s + dt_s;
                    if next_elapsed >= self.criteria.target_hold_s {
                        HoldState::Completed {
                            elapsed_s: self.criteria.target_hold_s,
                        }
                    } else {
                        HoldState::Holding {
                            elapsed_s: next_elapsed,
                            total_pause_s,
                        }
                    }
                }
                Err(HoldWaitReason::MissingTrackers(ids)) => {
                    let next_total = total_pause_s + dt_s;
                    if next_total > self.criteria.max_total_pause_s {
                        reset_occurred = true;
                        reset_reason =
                            Some(format!("trackers {ids:?} stale beyond cumulative grace"));
                        HoldState::Waiting {
                            reason: HoldWaitReason::MissingTrackers(ids),
                        }
                    } else {
                        HoldState::PausedStale {
                            elapsed_s,
                            pause_s: dt_s,
                            total_pause_s: next_total,
                            missing_ids: ids,
                        }
                    }
                }
                Err(reason) => {
                    let next_grace = grace_s + dt_s;
                    let next_total = total_pause_s + dt_s;
                    if next_grace > self.criteria.out_of_band_grace_s
                        || next_total > self.criteria.max_total_pause_s
                    {
                        reset_occurred = true;
                        reset_reason = Some(format_reason(&reason));
                        HoldState::Waiting { reason }
                    } else {
                        HoldState::OutOfBandGrace {
                            elapsed_s,
                            grace_s: next_grace,
                            total_pause_s: next_total,
                            reason,
                        }
                    }
                }
            },
        };

        self.state = next_state;
        self.snapshot(reset_occurred, reset_reason)
    }

    fn snapshot(&self, reset_occurred: bool, reset_reason: Option<String>) -> HoldSnapshot {
        let (elapsed_s, is_completed, is_holding_or_grace, is_paused, pause_reason) =
            match &self.state {
                HoldState::Waiting { .. } => (0.0, false, false, false, None),
                HoldState::Holding { elapsed_s, .. } => (*elapsed_s, false, true, false, None),
                HoldState::PausedStale {
                    elapsed_s,
                    missing_ids,
                    ..
                } => (
                    *elapsed_s,
                    false,
                    true,
                    true,
                    Some(format!("waiting for tracker(s) {missing_ids:?}")),
                ),
                HoldState::OutOfBandGrace {
                    elapsed_s, reason, ..
                } => (*elapsed_s, false, true, true, Some(format_reason(reason))),
                HoldState::Completed { elapsed_s } => (*elapsed_s, true, true, false, None),
            };
        HoldSnapshot {
            state: self.state.clone(),
            elapsed_s,
            target_s: self.criteria.target_hold_s,
            is_completed,
            is_holding_or_grace,
            is_paused,
            pause_reason,
            reset_occurred,
            reset_reason,
        }
    }
}

fn format_reason(reason: &HoldWaitReason) -> String {
    match reason {
        HoldWaitReason::MissingTrackers(ids) => format!("missing tracker(s) {ids:?}"),
        HoldWaitReason::MeanOutOfBand => "tracker average outside target band".to_owned(),
        HoldWaitReason::TrackersCold(ids) => format!("tracker(s) {ids:?} below minimum band"),
        HoldWaitReason::TrackersHot(ids) => format!("tracker(s) {ids:?} above upper band"),
        HoldWaitReason::RateTooFast => "tracker heating rate still settling".to_owned(),
        HoldWaitReason::BedNotTracking => "heat bed stabilizing near setpoint".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_criteria(hold_s: f64) -> HoldCriteria {
        HoldCriteria {
            mean_min_c: 39.5,
            mean_max_c: 40.5,
            tracker_min_c: 38.5,
            tracker_max_c: 41.5,
            exit_hysteresis_c: 0.5,
            entry_max_abs_rate_c_per_min: Some(1.2),
            exit_max_abs_rate_c_per_min: Some(1.8),
            min_rate_window_s: 45.0,
            bed_tracking_tolerance_c: Some(1.0),
            min_bed_temp_c: None,
            target_hold_s: hold_s,
            stale_reset_s: 20.0,
            max_total_pause_s: 60.0,
            out_of_band_grace_s: 5.0,
        }
    }

    #[test]
    fn quantization_bounce_and_short_rf_dropout_preserve_accurate_hold_time() {
        let mut tracker = HoldTracker::new(base_criteria(60.0));
        for _ in 0..30 {
            let snap = tracker.tick(HoldTickInput {
                dt_s: 1.0,
                fresh_temps: &[(1, 40.0)],
                missing_ids: &[],
                measured_rate_c_per_min: Some(0.2),
                rate_window_span_s: 60.0,
                bed_actual_c: Some(46.0),
                bed_cmd_c: 46,
            });
            assert!(!snap.is_completed);
        }
        assert!((tracker.snapshot(false, None).elapsed_s - 30.0).abs() < 1e-6);

        for _ in 0..10 {
            let snap = tracker.tick(HoldTickInput {
                dt_s: 1.0,
                fresh_temps: &[(1, 39.0)],
                missing_ids: &[],
                measured_rate_c_per_min: Some(0.1),
                rate_window_span_s: 60.0,
                bed_actual_c: Some(46.2),
                bed_cmd_c: 46,
            });
            assert!(!snap.reset_occurred);
        }
        assert!((tracker.snapshot(false, None).elapsed_s - 40.0).abs() < 1e-6);

        for _ in 0..8 {
            let snap = tracker.tick(HoldTickInput {
                dt_s: 1.0,
                fresh_temps: &[],
                missing_ids: &[1],
                measured_rate_c_per_min: Some(0.1),
                rate_window_span_s: 60.0,
                bed_actual_c: Some(46.0),
                bed_cmd_c: 46,
            });
            assert!(snap.is_paused);
            assert!(!snap.reset_occurred);
            assert!((snap.elapsed_s - 40.0).abs() < 1e-6);
        }

        let mut completed = false;
        for i in 1..=20 {
            let snap = tracker.tick(HoldTickInput {
                dt_s: 1.0,
                fresh_temps: &[(1, 40.0)],
                missing_ids: &[],
                measured_rate_c_per_min: Some(0.0),
                rate_window_span_s: 60.0,
                bed_actual_c: Some(45.8),
                bed_cmd_c: 46,
            });
            if i < 20 {
                assert!(!snap.is_completed);
            } else {
                completed = snap.is_completed;
            }
        }
        assert!(completed);
    }

    #[test]
    fn spatial_spread_across_trackers_still_holds_accurately() {
        let mut tracker = HoldTracker::new(base_criteria(30.0));
        for tick in 0..30 {
            let snap = tracker.tick(HoldTickInput {
                dt_s: 1.0,
                fresh_temps: &[(1, 39.0), (2, 41.0)],
                missing_ids: &[],
                measured_rate_c_per_min: Some(0.05),
                rate_window_span_s: 60.0,
                bed_actual_c: Some(44.2),
                bed_cmd_c: 44,
            });
            if tick == 29 {
                assert!(snap.is_completed);
            }
        }
    }

    #[test]
    fn repeated_flapping_resets_when_cumulative_pause_cap_exceeded() {
        let mut criteria = base_criteria(120.0);
        criteria.max_total_pause_s = 25.0;
        let mut tracker = HoldTracker::new(criteria);
        for _ in 0..20 {
            tracker.tick(HoldTickInput {
                dt_s: 1.0,
                fresh_temps: &[(1, 40.0)],
                missing_ids: &[],
                measured_rate_c_per_min: Some(0.0),
                rate_window_span_s: 60.0,
                bed_actual_c: Some(45.0),
                bed_cmd_c: 45,
            });
        }
        let mut saw_reset = false;
        for cycle in 0..3 {
            for _ in 0..10 {
                let snap = tracker.tick(HoldTickInput {
                    dt_s: 1.0,
                    fresh_temps: &[],
                    missing_ids: &[1],
                    measured_rate_c_per_min: Some(0.0),
                    rate_window_span_s: 60.0,
                    bed_actual_c: Some(45.0),
                    bed_cmd_c: 45,
                });
                if snap.reset_occurred {
                    saw_reset = true;
                }
            }
            if cycle < 2 {
                tracker.tick(HoldTickInput {
                    dt_s: 1.0,
                    fresh_temps: &[(1, 40.0)],
                    missing_ids: &[],
                    measured_rate_c_per_min: Some(0.0),
                    rate_window_span_s: 60.0,
                    bed_actual_c: Some(45.0),
                    bed_cmd_c: 45,
                });
            }
        }
        assert!(saw_reset);
    }

    #[test]
    fn zero_second_hold_still_waits_for_target_temperature_before_completing() {
        let mut tracker = HoldTracker::new(base_criteria(0.0));
        let cold = tracker.tick(HoldTickInput {
            dt_s: 1.0,
            fresh_temps: &[(1, 25.0)],
            missing_ids: &[],
            measured_rate_c_per_min: Some(0.0),
            rate_window_span_s: 60.0,
            bed_actual_c: Some(30.0),
            bed_cmd_c: 30,
        });
        assert!(!cold.is_completed);

        let arrived = tracker.tick(HoldTickInput {
            dt_s: 1.0,
            fresh_temps: &[(1, 40.0)],
            missing_ids: &[],
            measured_rate_c_per_min: Some(0.1),
            rate_window_span_s: 60.0,
            bed_actual_c: Some(46.0),
            bed_cmd_c: 46,
        });
        assert!(arrived.is_completed);
    }
}

//! Deterministic physical plant simulator modeling bed dynamics, ambient heat loss, drafts,
//! multi-tracker spatial spread, and SlimeNRF 0.5 C HID quantization.

/// Thermal parameters for one simulated tracker on the heat bed.
#[derive(Debug, Clone, Copy)]
pub struct TrackerPlantSpec {
    pub tracker_id: u8,
    /// Coupling from bed to tracker (`1/s`, typical `0.0025..0.0045`).
    pub alpha_bed_per_s: f64,
    /// Convective loss to ambient air (`1/s`, typical `0.0006..0.0016`).
    pub beta_ambient_per_s: f64,
    /// Self-heating rate (`C/s`, typical `0.0005..0.0015`).
    pub self_heat_c_per_s: f64,
    /// Initial tracker temperature (C).
    pub initial_temp_c: f64,
}

/// Complete physical plant configuration for closed-loop validation and GUI Simulation mode.
#[derive(Debug, Clone)]
pub struct PlantConfig {
    pub ambient_c: f64,
    pub initial_bed_c: f64,
    pub bed_max_heat_rate_c_per_s: f64,
    pub bed_heat_tau_s: f64,
    pub bed_cool_tau_s: f64,
    pub bed_pid_ripple_c: f64,
    pub quantize_half_degree: bool,
    pub trackers: Vec<TrackerPlantSpec>,
}

impl PlantConfig {
    /// Standard realistic plant with configurable room ambient temperature.
    #[must_use]
    pub fn realistic(ambient_c: f64) -> Self {
        let base_trk = (ambient_c + 2.5).max(16.0);
        Self {
            ambient_c,
            initial_bed_c: ambient_c,
            bed_max_heat_rate_c_per_s: 0.65,
            bed_heat_tau_s: 30.0,
            bed_cool_tau_s: 160.0,
            bed_pid_ripple_c: 0.2,
            quantize_half_degree: true,
            trackers: vec![
                TrackerPlantSpec {
                    tracker_id: 1,
                    alpha_bed_per_s: 0.0036,
                    beta_ambient_per_s: 0.0010,
                    self_heat_c_per_s: 0.0008,
                    initial_temp_c: base_trk,
                },
                TrackerPlantSpec {
                    tracker_id: 2,
                    alpha_bed_per_s: 0.0032,
                    beta_ambient_per_s: 0.0011,
                    self_heat_c_per_s: 0.0007,
                    initial_temp_c: base_trk - 0.5,
                },
                TrackerPlantSpec {
                    tracker_id: 3,
                    alpha_bed_per_s: 0.0034,
                    beta_ambient_per_s: 0.0009,
                    self_heat_c_per_s: 0.0009,
                    initial_temp_c: base_trk + 0.5,
                },
            ],
        }
    }
}

/// Stateful thermal plant stepping bed and tracker temperatures forward in time.
#[derive(Debug, Clone)]
pub struct SimulatedPlant {
    config: PlantConfig,
    ambient_c: f64,
    bed_target_c: f64,
    bed_actual_c: f64,
    tracker_temps_c: Vec<f64>,
    elapsed_s: f64,
}

impl SimulatedPlant {
    #[must_use]
    pub fn new(config: PlantConfig) -> Self {
        let tracker_temps_c = config.trackers.iter().map(|t| t.initial_temp_c).collect();
        let ambient_c = config.ambient_c;
        let bed_actual_c = config.initial_bed_c;
        Self {
            config,
            ambient_c,
            bed_target_c: 0.0,
            bed_actual_c,
            tracker_temps_c,
            elapsed_s: 0.0,
        }
    }

    pub fn set_bed_target(&mut self, temp_c: i32) {
        self.bed_target_c = f64::from(temp_c.max(0));
    }

    pub fn set_ambient(&mut self, ambient_c: f64) {
        self.ambient_c = ambient_c;
    }

    #[must_use]
    pub fn bed_actual_c(&self) -> f64 {
        let ripple =
            if self.bed_target_c > 0.0 && (self.bed_actual_c - self.bed_target_c).abs() < 1.0 {
                self.config.bed_pid_ripple_c * (self.elapsed_s * 0.25).sin()
            } else {
                0.0
            };
        self.bed_actual_c + ripple
    }

    #[must_use]
    pub fn tracker_readings(&self) -> Vec<(u8, f64, u8)> {
        self.config
            .trackers
            .iter()
            .zip(self.tracker_temps_c.iter())
            .map(|(spec, &true_t)| {
                let reported = if self.config.quantize_half_degree {
                    quantize_slime_temp(true_t)
                } else {
                    true_t
                };
                let raw = encode_slime_temp(reported);
                (spec.tracker_id, reported, raw)
            })
            .collect()
    }

    /// Advances the continuous physical plant by `dt_s` seconds using 0.2 s internal substeps.
    pub fn step(&mut self, dt_s: f64) {
        let substeps = (dt_s / 0.2).ceil().max(1.0) as usize;
        let h = dt_s / substeps as f64;
        for _ in 0..substeps {
            let bed_dot = if self.bed_target_c > self.bed_actual_c {
                ((self.bed_target_c - self.bed_actual_c) / self.config.bed_heat_tau_s)
                    .min(self.config.bed_max_heat_rate_c_per_s)
            } else {
                let cool_target = self.bed_target_c.max(self.ambient_c);
                (cool_target - self.bed_actual_c) / self.config.bed_cool_tau_s
            };
            self.bed_actual_c += bed_dot * h;

            for (spec, temp) in self
                .config
                .trackers
                .iter()
                .zip(self.tracker_temps_c.iter_mut())
            {
                let dtemp = spec.alpha_bed_per_s * (self.bed_actual_c - *temp)
                    - spec.beta_ambient_per_s * (*temp - self.ambient_c)
                    + spec.self_heat_c_per_s;
                *temp += dtemp * h;
            }
            self.elapsed_s += h;
        }
    }
}

#[must_use]
pub fn quantize_slime_temp(temp_c: f64) -> f64 {
    ((temp_c - 25.0) * 2.0).round() / 2.0 + 25.0
}

#[must_use]
pub fn encode_slime_temp(temp_c: f64) -> u8 {
    (((temp_c - 25.0) * 2.0) + 128.0).round().clamp(1.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::thermal::controller::{ControlInput, ControllerConfig, ThermalController};
    use crate::thermal::hold::{HoldCriteria, HoldTickInput, HoldTracker};
    use crate::thermal::rate::RateEstimator;

    fn run_smooth_ramp_scenario(
        mut plant: SimulatedPlant,
        target_rate_c_per_min: f64,
        end_temp_c: f64,
        max_bed_c: i32,
        draft_at_sec: Option<(u32, f64)>,
    ) -> (f64, f64, f64, bool, f64) {
        let readings0 = plant.tracker_readings();
        let mean0 = readings0.iter().map(|r| r.1).sum::<f64>() / readings0.len() as f64;
        let cfg = ControllerConfig {
            target_rate_c_per_min,
            max_bed_temp_c: max_bed_c,
            ..Default::default()
        };
        let mut ctrl = ThermalController::new(cfg, mean0, Some(plant.bed_actual_c()));
        let mut rate_est = RateEstimator::new(75.0, 20.0);
        let mut final_hold = HoldTracker::new(HoldCriteria {
            mean_min_c: end_temp_c - 0.75,
            mean_max_c: end_temp_c + 0.75,
            tracker_min_c: end_temp_c - 1.5,
            tracker_max_c: end_temp_c + 1.0,
            exit_hysteresis_c: 0.5,
            entry_max_abs_rate_c_per_min: Some(1.2),
            exit_max_abs_rate_c_per_min: Some(1.8),
            min_rate_window_s: 45.0,
            bed_tracking_tolerance_c: Some(1.0),
            min_bed_temp_c: None,
            target_hold_s: 180.0,
            stale_reset_s: 20.0,
            max_total_pause_s: 60.0,
            out_of_band_grace_s: 5.0,
        });

        let mut mid_ramp_rates = Vec::new();
        let mut peak_rate_c_per_min = 0.0_f64;
        let mut peak_temp_c = mean0;
        let mut hold_wall_s = 0.0;

        for sec in 1..=5400u32 {
            if let Some((t_draft, new_amb)) = draft_at_sec
                && sec == t_draft
            {
                plant.set_ambient(new_amb);
            }
            plant.step(1.0);
            let readings = plant.tracker_readings();
            let mean_c = readings.iter().map(|r| r.1).sum::<f64>() / readings.len() as f64;
            let max_c = readings
                .iter()
                .map(|r| r.1)
                .fold(f64::NEG_INFINITY, f64::max);
            peak_temp_c = peak_temp_c.max(max_c);
            rate_est.push(f64::from(sec), mean_c);
            let rate_s = rate_est.rate_c_per_second();
            let rate_m = rate_est.rate_c_per_minute();
            if let Some(rm) = rate_m {
                peak_rate_c_per_min = peak_rate_c_per_min.max(rm);
                if mean_c >= mean0 + 3.0 && mean_c <= end_temp_c - 2.5 {
                    mid_ramp_rates.push(rm);
                }
            }

            let fresh: Vec<(u8, f64)> = readings.iter().map(|r| (r.0, r.1)).collect();
            let hold_snap = final_hold.tick(HoldTickInput {
                dt_s: 1.0,
                fresh_temps: &fresh,
                missing_ids: &[],
                measured_rate_c_per_min: rate_m,
                rate_window_span_s: rate_est.span_seconds(),
                bed_actual_c: Some(plant.bed_actual_c()),
                bed_cmd_c: ctrl.current_bed_command_c(),
            });
            if hold_snap.is_holding_or_grace {
                hold_wall_s += 1.0;
            }

            let out = ctrl.step(ControlInput {
                dt_s: 1.0,
                tracker_mean_c: mean_c,
                tracker_max_c: max_c,
                any_tracker_stale: false,
                measured_rate_c_per_s: rate_s,
                rate_maturity: rate_est.maturity(),
                bed_actual_c: Some(plant.bed_actual_c()),
                stage_goal_c: end_temp_c,
                stage_span_c: (end_temp_c - mean0).max(1.0),
                final_end_temp_c: end_temp_c,
                is_holding: hold_snap.is_holding_or_grace,
            });
            if let Some(cmd) = out.publish_bed_c {
                plant.set_bed_target(cmd);
            }
            if hold_snap.is_completed {
                let avg_rate =
                    mid_ramp_rates.iter().sum::<f64>() / mid_ramp_rates.len().max(1) as f64;
                return (
                    avg_rate,
                    peak_rate_c_per_min,
                    peak_temp_c,
                    true,
                    hold_wall_s,
                );
            }
        }
        let avg_rate = mid_ramp_rates.iter().sum::<f64>() / mid_ramp_rates.len().max(1) as f64;
        (
            avg_rate,
            peak_rate_c_per_min,
            peak_temp_c,
            false,
            hold_wall_s,
        )
    }

    #[test]
    fn maintains_consistent_ramp_rate_across_cold_nominal_and_warm_ambients() {
        for ambient_c in [12.0, 23.0, 33.0] {
            let plant = PlantConfig::realistic(ambient_c);
            let (avg_rate, peak_rate, peak_temp, completed, hold_wall_s) =
                run_smooth_ramp_scenario(SimulatedPlant::new(plant), 0.5, 44.5, 62, None);
            assert!(
                completed,
                "ambient {ambient_c} C failed to complete calibration"
            );
            assert!(
                (avg_rate - 0.5).abs() <= 0.10,
                "ambient {ambient_c} C avg rate {avg_rate:.3} C/min outside 0.50 +- 0.10"
            );
            assert!(
                peak_rate < 2.0,
                "ambient {ambient_c} C peak rate {peak_rate:.3} C/min exceeded safe firmware limit (2.4 C/min)"
            );
            assert!(
                peak_temp <= 45.5,
                "ambient {ambient_c} C overshot to {peak_temp:.1} C"
            );
            assert!(
                (hold_wall_s - 180.0).abs() <= 3.0,
                "ambient {ambient_c} C hold duration {hold_wall_s:.1}s deviated from 180s"
            );
        }
    }

    #[test]
    fn recovers_from_sudden_mid_run_cold_draft() {
        let plant = PlantConfig::realistic(26.0);
        let (avg_rate, peak_rate, peak_temp, completed, hold_wall_s) =
            run_smooth_ramp_scenario(SimulatedPlant::new(plant), 0.5, 44.5, 62, Some((600, 16.0)));
        assert!(completed, "failed to finish after mid-run ambient drop");
        assert!(
            (avg_rate - 0.5).abs() <= 0.12,
            "draft avg rate {avg_rate:.3} C/min drifted too far"
        );
        assert!(peak_rate < 2.0, "peak rate {peak_rate:.3} C/min too fast");
        assert!(peak_temp <= 45.5, "overshot to {peak_temp:.1} C");
        assert!((hold_wall_s - 180.0).abs() <= 3.0);
    }

    #[test]
    fn single_quantized_tracker_with_thick_mat_stays_stable() {
        let plant = PlantConfig {
            ambient_c: 15.0,
            initial_bed_c: 15.0,
            bed_max_heat_rate_c_per_s: 0.5,
            bed_heat_tau_s: 35.0,
            bed_cool_tau_s: 200.0,
            bed_pid_ripple_c: 0.25,
            quantize_half_degree: true,
            trackers: vec![TrackerPlantSpec {
                tracker_id: 0,
                alpha_bed_per_s: 0.0022,
                beta_ambient_per_s: 0.0009,
                self_heat_c_per_s: 0.0005,
                initial_temp_c: 18.0,
            }],
        };
        let (avg_rate, peak_rate, peak_temp, completed, hold_wall_s) =
            run_smooth_ramp_scenario(SimulatedPlant::new(plant), 0.5, 44.5, 65, None);
        assert!(
            completed,
            "thick-mat cold-room single tracker failed to complete"
        );
        assert!(
            (avg_rate - 0.5).abs() <= 0.12,
            "thick-mat avg rate {avg_rate:.3} C/min drifted too far"
        );
        assert!(peak_rate < 2.0);
        assert!(peak_temp <= 45.5);
        assert!((hold_wall_s - 180.0).abs() <= 3.0);
    }

    #[test]
    fn step_hold_completes_every_plateau_with_accurate_dwell() {
        let mut plant = SimulatedPlant::new(PlantConfig::realistic(20.0));
        let readings0 = plant.tracker_readings();
        let mean0 = readings0.iter().map(|r| r.1).sum::<f64>() / readings0.len() as f64;
        let mut ctrl = ThermalController::new(
            ControllerConfig {
                target_rate_c_per_min: 0.5,
                max_bed_temp_c: 62,
                ..Default::default()
            },
            mean0,
            Some(plant.bed_actual_c()),
        );
        let mut rate_est = RateEstimator::new(75.0, 20.0);
        let steps = [28.0, 30.0, 32.0];
        let mut sec = 0u32;

        for &goal in &steps {
            let mut hold = HoldTracker::new(HoldCriteria {
                mean_min_c: goal - 0.5,
                mean_max_c: goal + 0.5,
                tracker_min_c: goal - 1.5,
                tracker_max_c: goal + 1.5,
                exit_hysteresis_c: 0.5,
                entry_max_abs_rate_c_per_min: Some(1.2),
                exit_max_abs_rate_c_per_min: Some(1.8),
                min_rate_window_s: 45.0,
                bed_tracking_tolerance_c: None,
                min_bed_temp_c: None,
                target_hold_s: 90.0,
                stale_reset_s: 20.0,
                max_total_pause_s: 60.0,
                out_of_band_grace_s: 5.0,
            });
            let mut held_ticks = 0.0;
            let mut done = false;
            for _ in 0..1800 {
                sec += 1;
                plant.step(1.0);
                let readings = plant.tracker_readings();
                let mean_c = readings.iter().map(|r| r.1).sum::<f64>() / readings.len() as f64;
                let max_c = readings
                    .iter()
                    .map(|r| r.1)
                    .fold(f64::NEG_INFINITY, f64::max);
                rate_est.push(f64::from(sec), mean_c);
                let fresh: Vec<(u8, f64)> = readings.iter().map(|r| (r.0, r.1)).collect();
                let snap = hold.tick(HoldTickInput {
                    dt_s: 1.0,
                    fresh_temps: &fresh,
                    missing_ids: &[],
                    measured_rate_c_per_min: rate_est.rate_c_per_minute(),
                    rate_window_span_s: rate_est.span_seconds(),
                    bed_actual_c: Some(plant.bed_actual_c()),
                    bed_cmd_c: ctrl.current_bed_command_c(),
                });
                if snap.is_holding_or_grace {
                    held_ticks += 1.0;
                }
                let out = ctrl.step(ControlInput {
                    dt_s: 1.0,
                    tracker_mean_c: mean_c,
                    tracker_max_c: max_c,
                    any_tracker_stale: false,
                    measured_rate_c_per_s: rate_est.rate_c_per_second(),
                    rate_maturity: rate_est.maturity(),
                    bed_actual_c: Some(plant.bed_actual_c()),
                    stage_goal_c: goal,
                    stage_span_c: 2.0,
                    final_end_temp_c: 32.0,
                    is_holding: snap.is_holding_or_grace,
                });
                if let Some(cmd) = out.publish_bed_c {
                    plant.set_bed_target(cmd);
                }
                if snap.is_completed {
                    assert!(
                        (held_ticks - 90.0_f64).abs() <= 3.0,
                        "step {goal} C held {held_ticks}s instead of 90s"
                    );
                    done = true;
                    break;
                }
            }
            assert!(done, "step {goal} C never completed hold");
        }
    }
}

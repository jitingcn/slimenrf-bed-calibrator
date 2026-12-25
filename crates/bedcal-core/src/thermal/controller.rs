//! Ambient-invariant bidirectional closed-loop heat-bed controller.

use crate::bambu::{MAX_BED_TEMP_C, MIN_BED_TEMP_C};

/// Tuning and safety limits for [`ThermalController`].
#[derive(Debug, Clone, PartialEq)]
pub struct ControllerConfig {
    /// Desired tracker ramp rate in `C/min` (e.g. `0.5`).
    pub target_rate_c_per_min: f64,
    /// Hard upper safety ceiling on commanded bed temperature (C).
    pub max_bed_temp_c: i32,
    /// Maximum allowed lead of reference trajectory ahead of measured tracker mean (C).
    pub max_ref_lead_c: f64,
    /// Braking zone distance below stage goal where desired rate smoothly tapers (C).
    pub braking_zone_c: f64,
    /// Minimum non-zero approach rate inside the braking zone so StepHold never crawls exponentially forever (`C/min`).
    pub approach_floor_rate_c_per_min: f64,
    /// Dynamic thermal head feedforward gain `K_ff` (`s`, C bed per C/s rate).
    pub k_ff_s: f64,
    /// Proportional temperature tracking gain `K_p` (C bed per C tracker error).
    pub k_p: f64,
    /// Full-maturity rate damping gain `K_r` (`s`, C bed per C/s rate error).
    pub k_r_s: f64,
    /// Ambient disturbance integral gain `K_i` (`1/s`).
    pub k_i: f64,
    /// Rate-error weight `tau_r` (`s`) inside the ambient disturbance integrator.
    pub tau_r_s: f64,
    /// Initial conduction deadtime before full integral gain applies (seconds).
    pub deadtime_ramp_s: f64,
    /// Lower bound on estimated ambient-loss offset `d_hat` (C; negative covers self-heating in warm enclosures).
    pub min_ambient_offset_c: f64,
    /// Upper bound on estimated ambient-loss offset `d_hat` (C).
    pub max_ambient_offset_c: f64,
    /// Deadband hysteresis for integer bed quantization (C).
    pub quant_hysteresis_c: f64,
    /// Minimum seconds between normal integer bed updates (bypassed on urgent downward cooling).
    pub min_command_interval_s: f64,
    /// Maximum upward integer step per command update (C).
    pub max_step_up_c: i32,
    /// Hard ceiling on the hottest individual tracker relative to `final_end_temp_c` (C).
    pub hottest_tracker_overshoot_cap_c: f64,
}

impl Default for ControllerConfig {
    fn default() -> Self {
        Self {
            target_rate_c_per_min: 0.5,
            max_bed_temp_c: 60,
            max_ref_lead_c: 1.0,
            braking_zone_c: 1.5,
            approach_floor_rate_c_per_min: 0.15,
            k_ff_s: 300.0,
            k_p: 2.0,
            k_r_s: 240.0,
            k_i: 0.012,
            tau_r_s: 120.0,
            deadtime_ramp_s: 35.0,
            min_ambient_offset_c: -8.0,
            max_ambient_offset_c: 25.0,
            quant_hysteresis_c: 0.65,
            min_command_interval_s: 10.0,
            max_step_up_c: 2,
            hottest_tracker_overshoot_cap_c: 0.5,
        }
    }
}

/// Measurements fed into one control tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlInput {
    pub dt_s: f64,
    pub tracker_mean_c: f64,
    pub tracker_max_c: f64,
    pub any_tracker_stale: bool,
    pub measured_rate_c_per_s: Option<f64>,
    /// Maturity in `[0.0, 1.0]` from [`crate::thermal::RateEstimator::maturity`].
    pub rate_maturity: f64,
    pub bed_actual_c: Option<f64>,
    pub stage_goal_c: f64,
    /// Size of the current step in C (used to scale braking zone on short 1-2 C steps).
    pub stage_span_c: f64,
    pub final_end_temp_c: f64,
    pub is_holding: bool,
}

/// Output of one control tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlOutput {
    pub reference_temp_c: f64,
    pub desired_rate_c_per_min: f64,
    pub continuous_bed_target_c: f64,
    pub ambient_offset_c: f64,
    pub bed_command_c: i32,
    pub publish_bed_c: Option<i32>,
}

/// Closed-loop cascade controller rejecting ambient temperature variations and holding flat plateaus.
#[derive(Debug, Clone)]
pub struct ThermalController {
    config: ControllerConfig,
    reference_temp_c: f64,
    ambient_offset_c: f64,
    current_bed_cmd_c: i32,
    seconds_since_cmd: f64,
    run_elapsed_s: f64,
    initialized: bool,
}

impl ThermalController {
    #[must_use]
    pub fn new(
        config: ControllerConfig,
        initial_tracker_c: f64,
        initial_bed_c: Option<f64>,
    ) -> Self {
        let max_cap = config.max_bed_temp_c.clamp(MIN_BED_TEMP_C, MAX_BED_TEMP_C);
        let initial_offset = initial_bed_c
            .map(|bed| (bed - initial_tracker_c).clamp(-2.0, 5.0))
            .unwrap_or(1.5);
        let initial_cmd = (initial_tracker_c + initial_offset)
            .round()
            .clamp(f64::from(MIN_BED_TEMP_C), f64::from(max_cap)) as i32;
        Self {
            config,
            reference_temp_c: initial_tracker_c,
            ambient_offset_c: initial_offset,
            current_bed_cmd_c: initial_cmd,
            seconds_since_cmd: 1_000.0,
            run_elapsed_s: 0.0,
            initialized: false,
        }
    }

    #[must_use]
    pub fn current_bed_command_c(&self) -> i32 {
        self.current_bed_cmd_c
    }

    #[must_use]
    pub fn ambient_offset_c(&self) -> f64 {
        self.ambient_offset_c
    }

    #[must_use]
    pub fn reference_temp_c(&self) -> f64 {
        self.reference_temp_c
    }

    /// Advances the controller by one monotonic tick `input.dt_s`.
    pub fn step(&mut self, input: ControlInput) -> ControlOutput {
        let dt = input.dt_s.max(0.0);
        self.seconds_since_cmd += dt;
        self.run_elapsed_s += dt;

        let max_cap_i32 = self
            .config
            .max_bed_temp_c
            .clamp(MIN_BED_TEMP_C, MAX_BED_TEMP_C);
        let max_cap = f64::from(max_cap_i32);
        let target_rate_c_per_s = self.config.target_rate_c_per_min / 60.0;

        let hottest_cap = input.final_end_temp_c + self.config.hottest_tracker_overshoot_cap_c;
        let hottest_excess = (input.tracker_max_c - hottest_cap).max(0.0);
        let hottest_limited = hottest_excess > 0.0;

        // Freeze trajectory, integrator, and upward commands when any selected tracker is stale,
        // while keeping bounded hottest-tracker emergency cooling active on live trackers.
        if input.any_tracker_stale && self.initialized {
            let mut publish_bed_c = None;
            if hottest_limited {
                let target_ceiling =
                    (input.tracker_mean_c + self.ambient_offset_c - 3.0 * hottest_excess - 1.5)
                        .round()
                        .clamp(f64::from(MIN_BED_TEMP_C), max_cap) as i32;
                let pullback = target_ceiling
                    .min(self.current_bed_cmd_c - 1)
                    .max(MIN_BED_TEMP_C);
                if target_ceiling < self.current_bed_cmd_c
                    && (self.seconds_since_cmd >= self.config.min_command_interval_s
                        || f64::from(self.current_bed_cmd_c - target_ceiling) >= 2.0)
                {
                    let next = target_ceiling.min(pullback);
                    self.current_bed_cmd_c = next;
                    self.seconds_since_cmd = 0.0;
                    publish_bed_c = Some(next);
                }
            }
            return ControlOutput {
                reference_temp_c: self.reference_temp_c,
                desired_rate_c_per_min: 0.0,
                continuous_bed_target_c: f64::from(self.current_bed_cmd_c),
                ambient_offset_c: self.ambient_offset_c,
                bed_command_c: self.current_bed_cmd_c,
                publish_bed_c,
            };
        }

        let desired_rate_c_per_s = if input.is_holding || hottest_limited {
            self.reference_temp_c = if hottest_limited {
                input.tracker_mean_c.min(input.stage_goal_c)
            } else {
                input.stage_goal_c
            };
            0.0
        } else {
            let remaining = (input.stage_goal_c - input.tracker_mean_c).max(0.0);
            let effective_brake = self
                .config
                .braking_zone_c
                .min((input.stage_span_c * 0.5).max(0.5));
            let floor_rate_c_per_s =
                (self.config.approach_floor_rate_c_per_min / 60.0).min(target_rate_c_per_s);
            let r_des = if remaining <= 0.2 {
                0.0
            } else if remaining < effective_brake {
                let linear = target_rate_c_per_s * (remaining / effective_brake);
                linear.max(floor_rate_c_per_s)
            } else {
                target_rate_c_per_s
            };

            // Advance reference at `r_des` (not `r*`) so proportional term never fights braking.
            if self.reference_temp_c < input.tracker_mean_c - 0.5 {
                self.reference_temp_c = input.tracker_mean_c;
            }
            let max_allowed_ref = input.tracker_mean_c + self.config.max_ref_lead_c;
            let next_ref = (self.reference_temp_c + r_des * dt).min(input.stage_goal_c);
            self.reference_temp_c = next_ref.min(max_allowed_ref).min(input.stage_goal_c);
            r_des
        };

        let temp_error = self.reference_temp_c - input.tracker_mean_c;
        let maturity = input.rate_maturity.clamp(0.0, 1.0);
        let rate_error = input
            .measured_rate_c_per_s
            .map(|r| desired_rate_c_per_s - r)
            .unwrap_or(0.0);
        let effective_k_r = self.config.k_r_s * maturity;

        let feedforward = self.config.k_ff_s * desired_rate_c_per_s;
        let overshoot_pullback = if hottest_limited {
            -3.0 * hottest_excess - 1.5
        } else {
            0.0
        };
        let raw_bed = input.tracker_mean_c
            + self.ambient_offset_c
            + feedforward
            + self.config.k_p * temp_error
            + effective_k_r * rate_error
            + overshoot_pullback;

        let drive = temp_error + self.config.tau_r_s * maturity * rate_error;
        let sat_high = (raw_bed > max_cap || hottest_limited) && drive > 0.0;
        let sat_low = raw_bed < f64::from(MIN_BED_TEMP_C) && drive < 0.0;
        let bed_heating_lag = input
            .bed_actual_c
            .is_some_and(|actual| f64::from(self.current_bed_cmd_c) - actual > 1.5)
            && drive > 0.0;
        let bed_cooling_lag = input
            .bed_actual_c
            .is_some_and(|actual| actual - f64::from(self.current_bed_cmd_c) > 1.5)
            && drive < 0.0;

        if !(sat_high || sat_low || bed_heating_lag || bed_cooling_lag) {
            let deadtime_scale =
                (self.run_elapsed_s / self.config.deadtime_ramp_s.max(1.0)).clamp(0.2, 1.0);
            self.ambient_offset_c =
                (self.ambient_offset_c + self.config.k_i * deadtime_scale * drive * dt).clamp(
                    self.config.min_ambient_offset_c,
                    self.config.max_ambient_offset_c,
                );
        }

        let updated_bed = (input.tracker_mean_c
            + self.ambient_offset_c
            + feedforward
            + self.config.k_p * temp_error
            + effective_k_r * rate_error
            + overshoot_pullback)
            .clamp(f64::from(MIN_BED_TEMP_C), max_cap);

        let mut publish_bed_c = None;
        let delta = updated_bed - f64::from(self.current_bed_cmd_c);
        let urgent_cooling = delta <= -2.0 || (hottest_limited && delta <= -0.75);

        if !self.initialized {
            let first = updated_bed
                .round()
                .clamp(f64::from(MIN_BED_TEMP_C), max_cap) as i32;
            self.current_bed_cmd_c = first;
            self.seconds_since_cmd = 0.0;
            self.initialized = true;
            publish_bed_c = Some(first);
        } else if urgent_cooling
            || (self.seconds_since_cmd >= self.config.min_command_interval_s
                && delta.abs() >= self.config.quant_hysteresis_c)
        {
            let desired_int = updated_bed
                .round()
                .clamp(f64::from(MIN_BED_TEMP_C), max_cap) as i32;
            let next_cmd = if desired_int > self.current_bed_cmd_c {
                (self.current_bed_cmd_c + self.config.max_step_up_c).min(desired_int)
            } else {
                desired_int
            };
            if next_cmd != self.current_bed_cmd_c {
                self.current_bed_cmd_c = next_cmd;
                self.seconds_since_cmd = 0.0;
                publish_bed_c = Some(next_cmd);
            }
        }

        ControlOutput {
            reference_temp_c: self.reference_temp_c,
            desired_rate_c_per_min: desired_rate_c_per_s * 60.0,
            continuous_bed_target_c: updated_bed,
            ambient_offset_c: self.ambient_offset_c,
            bed_command_c: self.current_bed_cmd_c,
            publish_bed_c,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passive_cooling_lag_freezes_negative_integrator_windup() {
        let mut ctrl = ThermalController::new(ControllerConfig::default(), 44.0, Some(52.0));
        let _ = ctrl.step(ControlInput {
            dt_s: 1.0,
            tracker_mean_c: 44.0,
            tracker_max_c: 44.0,
            any_tracker_stale: false,
            measured_rate_c_per_s: Some(0.0),
            rate_maturity: 1.0,
            bed_actual_c: Some(52.0),
            stage_goal_c: 44.5,
            stage_span_c: 20.0,
            final_end_temp_c: 44.5,
            is_holding: true,
        });
        let offset_before = ctrl.ambient_offset_c();
        for _ in 0..30 {
            let cmd = ctrl.current_bed_command_c();
            let _ = ctrl.step(ControlInput {
                dt_s: 1.0,
                tracker_mean_c: 44.9,
                tracker_max_c: 44.9,
                any_tracker_stale: false,
                measured_rate_c_per_s: Some(0.005),
                rate_maturity: 1.0,
                bed_actual_c: Some(f64::from(cmd) + 5.0),
                stage_goal_c: 44.5,
                stage_span_c: 20.0,
                final_end_temp_c: 44.5,
                is_holding: true,
            });
        }
        assert!(
            (ctrl.ambient_offset_c() - offset_before).abs() < 1e-9,
            "passive cooling lag wound ambient offset from {offset_before} to {}",
            ctrl.ambient_offset_c()
        );
    }

    #[test]
    fn stale_tracker_freezes_trajectory_and_integrator_but_allows_bounded_hot_pullback() {
        let mut ctrl = ThermalController::new(ControllerConfig::default(), 43.5, Some(48.5));
        let _ = ctrl.step(ControlInput {
            dt_s: 1.0,
            tracker_mean_c: 43.5,
            tracker_max_c: 43.5,
            any_tracker_stale: false,
            measured_rate_c_per_s: Some(0.008),
            rate_maturity: 1.0,
            bed_actual_c: Some(48.5),
            stage_goal_c: 44.5,
            stage_span_c: 15.0,
            final_end_temp_c: 44.5,
            is_holding: false,
        });
        let ref_before = ctrl.reference_temp_c();
        let offset_before = ctrl.ambient_offset_c();
        let cmd_before = ctrl.current_bed_command_c();

        let out_stale = ctrl.step(ControlInput {
            dt_s: 5.0,
            tracker_mean_c: 43.5,
            tracker_max_c: 43.5,
            any_tracker_stale: true,
            measured_rate_c_per_s: Some(0.0),
            rate_maturity: 1.0,
            bed_actual_c: Some(48.5),
            stage_goal_c: 44.5,
            stage_span_c: 15.0,
            final_end_temp_c: 44.5,
            is_holding: false,
        });
        assert_eq!(out_stale.publish_bed_c, None);
        assert_eq!(ctrl.reference_temp_c(), ref_before);
        assert_eq!(ctrl.ambient_offset_c(), offset_before);
        assert_eq!(ctrl.current_bed_command_c(), cmd_before);

        let out_hot = ctrl.step(ControlInput {
            dt_s: 1.0,
            tracker_mean_c: 44.0,
            tracker_max_c: 46.2,
            any_tracker_stale: true,
            measured_rate_c_per_s: Some(0.01),
            rate_maturity: 1.0,
            bed_actual_c: Some(49.0),
            stage_goal_c: 44.5,
            stage_span_c: 15.0,
            final_end_temp_c: 44.5,
            is_holding: false,
        });
        let pulled = out_hot
            .publish_bed_c
            .expect("must pull back on hot overshoot");
        assert!(pulled < cmd_before);

        for _ in 0..10 {
            let _ = ctrl.step(ControlInput {
                dt_s: 1.0,
                tracker_mean_c: 44.0,
                tracker_max_c: 46.2,
                any_tracker_stale: true,
                measured_rate_c_per_s: Some(0.01),
                rate_maturity: 1.0,
                bed_actual_c: Some(49.0),
                stage_goal_c: 44.5,
                stage_span_c: 15.0,
                final_end_temp_c: 44.5,
                is_holding: false,
            });
        }
        assert_eq!(ctrl.current_bed_command_c(), pulled);
        assert!(ctrl.current_bed_command_c() >= 38);
    }
}

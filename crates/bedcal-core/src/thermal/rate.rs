//! Sliding-window ordinary least-squares (OLS) slope estimator for 0.5 C quantized temperature streams.

use std::collections::VecDeque;

/// Estimates heating rate (`C/s` and `C/min`) over a continuous sliding time window.
///
/// Unlike two-point differencing `(last - first) / dt`, OLS regression uses every 1 Hz sample in
/// the window and suppresses 0.5 C HID quantization noise by roughly an order of magnitude.
#[derive(Debug, Clone)]
pub struct RateEstimator {
    window_seconds: f64,
    min_span_seconds: f64,
    full_maturity_seconds: f64,
    min_samples: usize,
    samples: VecDeque<(f64, f64)>,
}

impl RateEstimator {
    #[must_use]
    pub fn new(window_seconds: f64, min_span_seconds: f64) -> Self {
        let win = window_seconds.max(10.0);
        let min_span = min_span_seconds.clamp(5.0, win);
        Self {
            window_seconds: win,
            min_span_seconds: min_span,
            full_maturity_seconds: (win * 0.8).max(min_span + 10.0).min(win),
            min_samples: 5,
            samples: VecDeque::with_capacity(128),
        }
    }

    /// Appends one monotonic `(elapsed_s, temp_c)` observation and evicts samples older than the window.
    pub fn push(&mut self, elapsed_s: f64, temp_c: f64) {
        if !elapsed_s.is_finite() || !temp_c.is_finite() {
            return;
        }
        if let Some(&(last_t, _)) = self.samples.back()
            && elapsed_s < last_t
        {
            return;
        }
        self.samples.push_back((elapsed_s, temp_c));
        let cutoff = elapsed_s - self.window_seconds;
        while let Some(&(t, _)) = self.samples.front() {
            if t < cutoff {
                self.samples.pop_front();
            } else {
                break;
            }
        }
    }

    /// Elapsed time span currently spanned by the retained OLS window (seconds).
    #[must_use]
    pub fn span_seconds(&self) -> f64 {
        match (self.samples.front(), self.samples.back()) {
            (Some(&(first_t, _)), Some(&(last_t, _))) => (last_t - first_t).max(0.0),
            _ => 0.0,
        }
    }

    /// Maturity weight in `[0.0, 1.0]` scaling rate-feedback gain so early short-window 0.5 C ticks
    /// do not inject quantization spikes into the bed setpoint.
    #[must_use]
    pub fn maturity(&self) -> f64 {
        let span = self.span_seconds();
        if span < self.min_span_seconds {
            return 0.0;
        }
        let denom = (self.full_maturity_seconds - self.min_span_seconds).max(1.0);
        ((span - self.min_span_seconds) / denom).clamp(0.0, 1.0)
    }

    /// Computes the OLS slope in `C/s`, returning `None` until `min_span_seconds` has elapsed.
    #[must_use]
    pub fn rate_c_per_second(&self) -> Option<f64> {
        if self.samples.len() < self.min_samples || self.span_seconds() < self.min_span_seconds {
            return None;
        }
        let n = self.samples.len() as f64;
        let t_mean = self.samples.iter().map(|(t, _)| *t).sum::<f64>() / n;
        let y_mean = self.samples.iter().map(|(_, y)| *y).sum::<f64>() / n;
        let mut num = 0.0;
        let mut den = 0.0;
        for &(t, y) in &self.samples {
            let dt = t - t_mean;
            num += dt * (y - y_mean);
            den += dt * dt;
        }
        if den <= 1e-9 {
            return None;
        }
        Some(num / den)
    }

    /// Computes the OLS slope in `C/min`.
    #[must_use]
    pub fn rate_c_per_minute(&self) -> Option<f64> {
        self.rate_c_per_second().map(|r| r * 60.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovers_true_ramp_rate_under_half_degree_quantization() {
        let mut est = RateEstimator::new(75.0, 20.0);
        let true_rate_c_per_min = 0.5;
        let true_rate_c_per_s = true_rate_c_per_min / 60.0;
        for sec in 0..=180 {
            let t = f64::from(sec);
            let true_temp = 25.0 + true_rate_c_per_s * t;
            let quantized = (true_temp * 2.0).round() / 2.0;
            est.push(t, quantized);
        }
        let estimated = est.rate_c_per_minute().expect("rate ready");
        assert!(
            (estimated - true_rate_c_per_min).abs() < 0.08,
            "expected ~{true_rate_c_per_min} C/min, got {estimated:.3} C/min"
        );
        assert!((est.maturity() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn returns_none_before_minimum_span() {
        let mut est = RateEstimator::new(75.0, 20.0);
        for sec in 0..15 {
            est.push(f64::from(sec), 25.0);
        }
        assert!(est.rate_c_per_second().is_none());
        assert_eq!(est.maturity(), 0.0);
    }
}

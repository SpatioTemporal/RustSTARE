//! Minimal std-only timing harness. Reports raw descriptive timings
//! (min / median / max ns per iteration); no statistical analysis.

use std::hint::black_box;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy)]
pub struct Config {
    pub warmup_iters: u64,
    pub samples: usize,
    pub iters_per_sample: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            warmup_iters: 100_000,
            samples: 30,
            iters_per_sample: 100_000,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Report {
    pub name: String,
    pub config: Config,
    /// Sorted ns-per-iteration, one entry per sample.
    pub ns_per_iter: Vec<f64>,
}

impl Report {
    pub fn min(&self) -> f64 {
        self.ns_per_iter[0]
    }
    pub fn max(&self) -> f64 {
        self.ns_per_iter[self.ns_per_iter.len() - 1]
    }
    pub fn median(&self) -> f64 {
        let v = &self.ns_per_iter;
        let n = v.len();
        if n % 2 == 1 {
            v[n / 2]
        } else {
            (v[n / 2 - 1] + v[n / 2]) / 2.0
        }
    }
}

impl std::fmt::Display for Report {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}: min {:.2} ns/iter, median {:.2} ns/iter, max {:.2} ns/iter \
             ({} samples x {} iterations, {} warmup iterations)",
            self.name,
            self.min(),
            self.median(),
            self.max(),
            self.config.samples,
            self.config.iters_per_sample,
            self.config.warmup_iters,
        )
    }
}

/// Runs `f` for warmup, then times `samples` batches of `iters_per_sample` calls.
pub fn measure<R>(name: &str, config: Config, mut f: impl FnMut() -> R) -> Report {
    assert!(config.samples > 0 && config.iters_per_sample > 0);
    for _ in 0..config.warmup_iters {
        black_box(f());
    }
    let mut totals = Vec::with_capacity(config.samples);
    for _ in 0..config.samples {
        let start = Instant::now();
        for _ in 0..config.iters_per_sample {
            black_box(f());
        }
        totals.push(start.elapsed());
    }
    Report::from_sample_totals(name, config, &totals)
}

impl Report {
    /// Builds a report from the total elapsed time of each sample batch.
    pub fn from_sample_totals(name: &str, config: Config, totals: &[Duration]) -> Report {
        let mut ns_per_iter: Vec<f64> = totals
            .iter()
            .map(|d| d.as_nanos() as f64 / config.iters_per_sample as f64)
            .collect();
        ns_per_iter.sort_by(|a, b| a.total_cmp(b));
        Report {
            name: name.to_string(),
            config,
            ns_per_iter,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_warmup_plus_all_samples_and_reports_counts() {
        let config = Config {
            warmup_iters: 3,
            samples: 4,
            iters_per_sample: 5,
        };
        let mut calls = 0u64;
        let report = measure("x", config, || calls += 1);
        assert_eq!(calls, 3 + 4 * 5);
        assert_eq!(report.ns_per_iter.len(), 4);
        let text = report.to_string();
        assert!(
            text.contains("4 samples x 5 iterations, 3 warmup"),
            "{text}"
        );
    }

    #[test]
    fn median_min_max_are_order_statistics() {
        let mk = |v: &[f64]| Report {
            name: String::new(),
            config: Config::default(),
            ns_per_iter: v.to_vec(),
        };
        let odd = mk(&[1.0, 2.0, 9.0]);
        assert_eq!((odd.min(), odd.median(), odd.max()), (1.0, 2.0, 9.0));
        assert_eq!(mk(&[1.0, 2.0, 4.0, 10.0]).median(), 3.0);
    }

    #[test]
    fn sample_totals_are_normalised_per_iteration_and_sorted() {
        let config = Config {
            warmup_iters: 0,
            samples: 3,
            iters_per_sample: 10,
        };
        let totals = [
            Duration::from_nanos(300),
            Duration::from_nanos(100),
            Duration::from_nanos(200),
        ];
        let r = Report::from_sample_totals("x", config, &totals);
        assert_eq!(r.ns_per_iter, vec![10.0, 20.0, 30.0]);
    }
}

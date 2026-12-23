//! Bounded, process-local picture loader statistics. Never retain paths or file names.
use parking_lot::Mutex;
use std::{collections::VecDeque, time::Duration};

#[derive(Clone, Copy)]
struct Sample {
    elapsed: Duration,
    cached: bool,
    failed: bool,
}
const LIMIT: usize = 128;
static RECENT: Mutex<VecDeque<Sample>> = Mutex::new(VecDeque::new());

#[derive(Default)]
pub(crate) struct Summary {
    pub count: usize,
    pub cached: usize,
    pub failed: usize,
    pub mean: Duration,
    pub p95: Duration,
}

pub(super) fn record(elapsed: Duration, cached: bool, failed: bool) {
    let mut samples = RECENT.lock();
    if samples.len() == LIMIT {
        samples.pop_front();
    }
    samples.push_back(Sample {
        elapsed,
        cached,
        failed,
    });
}
pub(crate) fn summary() -> Summary {
    let samples = RECENT.lock().clone();
    summarize(&samples)
}
fn summarize(samples: &VecDeque<Sample>) -> Summary {
    if samples.is_empty() {
        return Summary::default();
    }
    let mut times: Vec<_> = samples.iter().map(|s| s.elapsed).collect();
    times.sort_unstable();
    Summary {
        count: times.len(),
        cached: samples.iter().filter(|s| s.cached).count(),
        failed: samples.iter().filter(|s| s.failed).count(),
        mean: times.iter().copied().sum::<Duration>() / u32::try_from(times.len()).unwrap_or(1),
        p95: times[(95 * times.len()).div_ceil(100) - 1],
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn performance_picture_stats() {
        let samples = (1..=100)
            .rev()
            .map(|i| Sample {
                elapsed: Duration::from_millis(i),
                cached: i <= 70,
                failed: i == 90,
            })
            .collect();
        let s = summarize(&samples);
        assert_eq!((s.count, s.cached, s.failed), (100, 70, 1));
        assert_eq!(s.p95, Duration::from_millis(95));
        assert_eq!(s.mean, Duration::from_micros(50500));
        assert_eq!(summarize(&VecDeque::new()).count, 0);
    }
}

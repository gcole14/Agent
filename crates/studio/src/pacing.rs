use std::time::{Duration, Instant};
use winit::window::Window;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Active,
    Ambient,
    Quiet,
    Suspended,
}
impl Mode {
    pub fn choose(hidden: bool, quiet: bool, elapsed: Duration) -> Self {
        if hidden {
            Self::Suspended
        } else if quiet {
            Self::Quiet
        } else if elapsed >= Duration::from_secs(4) {
            Self::Ambient
        } else {
            Self::Active
        }
    }
    pub fn interval(self, refresh_mhz: u32) -> Option<Duration> {
        match self {
            Self::Suspended => None,
            Self::Active => Some(Duration::from_secs_f64(
                1000. / f64::from(refresh_mhz.clamp(30000, 120000)),
            )),
            Self::Ambient => Some(Duration::from_millis(50)),
            Self::Quiet => Some(Duration::from_millis(250)),
        }
    }
}

pub struct Benchmark {
    start: Instant,
    last: Option<Instant>,
    stage: usize,
    intervals: Vec<f64>,
    draws: Vec<f64>,
    minimized: bool,
}
impl Benchmark {
    pub fn new(w: &Window) -> Self {
        println!(
            "Benchmark {:?} at {:?} mHz, scale {}",
            w.inner_size(),
            w.current_monitor()
                .and_then(|m| m.refresh_rate_millihertz()),
            w.scale_factor()
        );
        Self {
            start: Instant::now(),
            last: None,
            stage: 0,
            intervals: Vec::new(),
            draws: Vec::new(),
            minimized: false,
        }
    }
    pub fn mode(&self) -> Mode {
        [Mode::Active, Mode::Ambient, Mode::Quiet, Mode::Suspended][self.stage]
    }
    pub fn frame(&mut self, begin: Instant) {
        if self.start.elapsed() < Duration::from_secs(2) {
            return;
        }
        if let Some(last) = self.last.replace(begin) {
            self.intervals.push((begin - last).as_secs_f64() * 1000.);
        }
        self.draws.push(begin.elapsed().as_secs_f64() * 1000.);
    }
    pub fn advance(&mut self, w: &Window) -> bool {
        let seconds = if self.stage < 2 { 60 } else { 5 };
        if self.stage == 3 && w.is_minimized() == Some(true) {
            self.minimized = true;
        }
        if self.start.elapsed() < Duration::from_secs(seconds + 2) {
            return false;
        }
        let mode = self.mode();
        println!(
            "{mode:?} {seconds}s frames={} interval ms p50/p95/p99 {:?}, draw wall ms {:?}, OS minimized={}",
            self.draws.len(),
            percentiles(&mut self.intervals),
            percentiles(&mut self.draws),
            self.minimized
        );
        if self.stage == 3 {
            return true;
        }
        self.stage += 1;
        self.intervals.clear();
        self.draws.clear();
        self.last = None;
        if self.stage == 3 {
            w.set_minimized(true);
        }
        self.start = Instant::now();
        false
    }
}
fn percentiles(samples: &mut [f64]) -> Option<[f64; 3]> {
    if samples.is_empty() {
        return None;
    }
    samples.sort_unstable_by(f64::total_cmp);
    Some(
        [50, 95, 99]
            .map(|p| (samples[(samples.len() * p).div_ceil(100) - 1] * 100.).round() / 100.),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pacing_priority() {
        assert!(Mode::Active.interval(60000) > Mode::Active.interval(120000));
        assert_eq!(Mode::choose(false, false, Duration::ZERO), Mode::Active);
        assert_eq!(
            Mode::choose(false, false, Duration::from_secs(4)),
            Mode::Ambient
        );
        assert_eq!(Mode::choose(false, true, Duration::ZERO), Mode::Quiet);
        assert_eq!(
            Mode::choose(true, true, Duration::ZERO).interval(60000),
            None
        );
    }
    #[test]
    fn statistics() {
        assert_eq!(percentiles(&mut []), None);
        assert_eq!(percentiles(&mut [5., 3., 1., 4., 2.]), Some([3., 5., 5.]));
    }
}

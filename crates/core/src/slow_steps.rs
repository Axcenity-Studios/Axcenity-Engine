//! `AXCENITY_SLOW_STEPS=<ms>`: a measuring switch that names what makes a
//! frame stutter. Each frame step, part of one and drawing section that
//! takes longer than that many milliseconds is printed (`docs/benchmarks.md`).

use web_time::Instant;

/// The switch's limit in milliseconds, read once; `None` when unset.
pub fn limit_ms() -> Option<f64> {
    static LIMIT: std::sync::OnceLock<Option<f64>> = std::sync::OnceLock::new();
    *LIMIT.get_or_init(|| {
        std::env::var("AXCENITY_SLOW_STEPS")
            .ok()
            .and_then(|ms| ms.trim().parse::<f64>().ok())
            .filter(|ms| *ms >= 0.0)
    })
}

/// Times the parts of one piece of work in turn: each [`lap`](Self::lap)
/// over the limit prints `slow <what> part <name>: <ms> ms`. Costs nothing
/// with the switch unset.
pub struct Parts {
    what: &'static str,
    since: Option<(f64, Instant)>,
}

impl Parts {
    /// Starts timing `what`'s first part.
    pub fn new(what: &'static str) -> Self {
        Self {
            what,
            since: limit_ms().map(|limit| (limit, Instant::now())),
        }
    }

    /// Ends the part called `name` and starts the next.
    pub fn lap(&mut self, name: &str) {
        if let Some((limit, since)) = &mut self.since {
            let ms = since.elapsed().as_secs_f64() * 1000.0;
            if ms > *limit {
                eprintln!("slow {} part {name}: {ms:.1} ms", self.what);
            }
            *since = Instant::now();
        }
    }
}

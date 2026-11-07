//! Load-stage timing for load-time work (off unless asked for).
use std::sync::OnceLock;
use std::time::Instant;

/// When the first timer started (the stages' running total).
static FIRST: OnceLock<Instant> = OnceLock::new();

/// `KH2_LOAD_TIMES=1`: each load stage's time on stderr (load-time work).
pub struct LoadTimer {
    last: Instant,
    on: bool,
}

impl LoadTimer {
    pub fn new() -> Self {
        FIRST.get_or_init(Instant::now);
        Self {
            last: Instant::now(),
            on: std::env::var_os("KH2_LOAD_TIMES").is_some(),
        }
    }

    pub fn mark(&mut self, stage: &str) {
        if self.on {
            let ms = |t: Instant| t.elapsed().as_secs_f64() * 1e3;
            eprintln!(
                "load: {stage} {:.0} ms (at {:.0} ms)",
                ms(self.last),
                FIRST.get().map_or(0., |&t| ms(t))
            );
        }
        self.last = Instant::now();
    }
}

/// `KH2RW_TRACE=<file>`: one line per mark appended to the file, with the
/// wall clock (ms since the Unix epoch), the process id and the label, so a
/// hand-over between parts can be timed across processes and inside one.
pub fn trace(label: &str) {
    use std::io::Write;
    let Some(path) = std::env::var_os("KH2RW_TRACE") else {
        return;
    };
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0., |d| d.as_secs_f64() * 1e3);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(f, "{ms:.1} {} {label}", std::process::id());
    }
}

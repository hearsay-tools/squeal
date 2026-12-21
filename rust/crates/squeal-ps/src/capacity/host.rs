//! TypeScript `ProcHostCpu`: the host's busy cores over the window between two reads.

use squeal_presence::host::ProcRoot;

use crate::proc_parse::cpu_time;
use crate::ticks_to_ms;

/// `TICKS_PER_SECOND`, `ProcSource::clock_ticks` (`src/core/daemon/terminate.ts`).
const CLOCK_TICKS: f64 = 100.0;

/// The previous read: when, and the busy ticks then.
#[derive(Clone, Copy)]
struct Last {
    at_ms: f64,
    busy: f64,
}

pub(super) struct HostWindow {
    proc: ProcRoot,
    last: Option<Last>,
}

impl HostWindow {
    /// `createHostCpu`: `None` where `/proc/stat` has no readable `cpu` line. It reads only
    /// `/proc/stat`, where TypeScript reads every host file of `PsSource.host()` and keeps
    /// `cpuTime`; the value is the same.
    pub fn open(proc: ProcRoot) -> Option<Self> {
        busy(&proc)?;
        Some(Self { proc, last: None })
    }

    /// `ProcHostCpu.read`.
    pub fn read(&mut self, now: &mut dyn FnMut() -> f64) -> Option<f64> {
        let busy = busy(&self.proc);
        let at_ms = now();
        let last = self.last;
        self.last = busy.map(|busy| Last { at_ms, busy });
        let (last, this) = (last?, self.last?);
        if this.at_ms <= last.at_ms {
            return None;
        }
        Some(ticks_to_ms(this.busy - last.busy, CLOCK_TICKS) / (this.at_ms - last.at_ms))
    }
}

fn busy(proc: &ProcRoot) -> Option<f64> {
    cpu_time(proc.text("stat").as_deref()).map(|t| t.busy)
}

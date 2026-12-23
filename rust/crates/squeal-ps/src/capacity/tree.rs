//! TypeScript `ProcTreeCpu`: the cores one daemon's process tree used over the window between
//! two reads, with `squeal ps`' arithmetic and the daemon as its only row.

use squeal_keys::js::js_trim;
use squeal_presence::host::ProcRoot;

use crate::js::{number_text, string_to_number};
use crate::model::measure::{Sample, measure};
use crate::model::pids::PidSet;
use crate::{ProcSource, PsSource};

pub(super) struct TreeWindow {
    pid: f64,
    proc: ProcRoot,
    source: ProcSource,
    last: Option<Sample>,
}

impl TreeWindow {
    /// `createTreeCpu`: `None` where the daemon's own process cannot be read.
    pub fn open(pid: f64, proc: ProcRoot, source: ProcSource) -> Option<Self> {
        let table = source.process_table(Some(&[pid]), None).ok()?;
        table.contains(pid).then_some(Self {
            pid,
            proc,
            source,
            last: None,
        })
    }

    /// `ProcTreeCpu.read`, and how many processes the read listed.
    pub fn read(&mut self, now: &mut dyn FnMut() -> f64) -> (Option<f64>, usize) {
        let pids = self.tree();
        // `ProcSource::process_table` reads only these pids, and fails only on macOS.
        let table = self
            .source
            .process_table(Some(&pids), None)
            .unwrap_or_default();
        let sample = Sample {
            at_ms: now(),
            table,
            host: None,
        };
        let present = sample.table.contains(self.pid);
        let last = std::mem::replace(&mut self.last, present.then_some(sample));
        let (Some(last), Some(this)) = (last, self.last.as_ref()) else {
            return (None, pids.len());
        };
        let cores = measure(&self.source, &last, this, &[self.pid])
            .get(self.pid)
            .and_then(|cost| cost.cpu_pct)
            .map(|pct| pct / 100.0);
        (cores, pids.len())
    }

    /// `ProcTreeCpu.reset`.
    pub fn reset(&mut self) {
        self.last = None;
    }

    /// `#tree`: the daemon and every process below it now, in the order first seen.
    fn tree(&self) -> Vec<f64> {
        let mut seen = PidSet::new();
        let mut queue = vec![self.pid];
        while let Some(pid) = queue.pop() {
            if seen.insert(pid) {
                queue.extend(self.children(pid));
            }
        }
        seen.to_vec()
    }

    /// `#children`: `pid`'s children from its threads' `children` files; none when it left.
    fn children(&self, pid: f64) -> Vec<f64> {
        let dir = number_text(pid);
        let Some(tasks) = self.proc.names(&format!("{dir}/task")) else {
            return Vec::new();
        };
        let mut children = Vec::new();
        for task in tasks {
            let task = String::from_utf8_lossy(&task);
            // TypeScript reads it as `latin1`; the file is ASCII digits and spaces.
            let Ok(bytes) = self.proc.bytes(&format!("{dir}/task/{task}/children")) else {
                continue;
            };
            let text: String = bytes.iter().map(|&b| char::from(b)).collect();
            let text = js_trim(&text);
            if !text.is_empty() {
                children.extend(text.split(' ').map(string_to_number));
            }
        }
        children
    }
}

//! How many files one backlog part takes (032-1209). A tool that starts anew for
//! every call pays its start and its plugins again for each part. So a part grows
//! by what the calls here took, but an edit waits for the running part: one call
//! takes at most half longer than a part of `PART_FILES` did.
use super::*;
use std::time::Duration;

/// A part of an edit, and the first and smallest part of a backlog.
pub(crate) const PART_FILES: usize = 16;
/// The most a failed call or a moved input can cost.
const MOST_FILES: usize = 256;
/// Of names in one command line.
const MOST_BYTES: usize = 128 * 1024;

/// It outlives a superseded pass, which closes its session.
#[derive(Default)]
pub(super) struct Pace {
    /// What a call for `PART_FILES` files took.
    base: Duration,
    next: usize,
    /// Files of a failed larger call, asked again in small parts.
    small: usize,
}
impl Pace {
    pub fn take(&self, queue: &[Id], paths: &Paths) -> usize {
        if self.small > 0 || self.next <= PART_FILES {
            return PART_FILES;
        }
        let mut bytes = 0;
        let fits = queue.iter().take(self.next).take_while(|&&id| {
            bytes += paths.name(id).len() + 1;
            bytes <= MOST_BYTES
        });
        fits.count().max(PART_FILES)
    }
    /// One call answered. `limit` is the time after which the tool is ended.
    pub fn answered(&mut self, files: usize, took: Duration, limit: Duration) {
        self.small = self.small.saturating_sub(files);
        if files < PART_FILES {
            return; // The end of a queue says nothing about a full part.
        }
        if files == PART_FILES || took < self.base {
            self.base = took;
        }
        let each =
            (took - self.base).as_secs_f64() / files.saturating_sub(PART_FILES).max(1) as f64;
        let room = self.base.as_secs_f64() / 2.;
        let fit = PART_FILES + (room / each).min(MOST_FILES as f64) as usize;
        self.next = fit.min(files * 2).min(MOST_FILES);
        // A third of the limit stays free. And a gain this small only measures noise.
        if self.base * 9 > limit * 4 || self.next < PART_FILES * 5 / 4 {
            self.next = PART_FILES;
        }
    }
    /// No file of this call has an answer. In small parts one bad file costs
    /// what it always did.
    pub fn failed(&mut self, files: usize) {
        self.small = files;
        self.next = PART_FILES;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The part sizes of a backlog when a call takes `start + files * each` ms.
    fn sizes(start: u64, each: f64, limit: u64) -> Vec<usize> {
        let mut paths = Paths::default();
        let queue: Vec<_> = (0..2000)
            .map(|i| paths.intern(&format!("{i}.js")))
            .collect();
        let (mut pace, mut sizes, mut left) = (Pace::default(), vec![], queue.as_slice());
        while !left.is_empty() {
            let n = pace.take(left, &paths).min(left.len());
            let took = Duration::from_secs_f64((start as f64 + n as f64 * each) / 1000.);
            pace.answered(n, took, Duration::from_millis(limit));
            sizes.push(n);
            left = &left[n..];
        }
        sizes
    }

    #[test]
    fn a_slow_start_makes_parts_large_and_no_call_much_longer() {
        assert_eq!(sizes(600, 0., 5000)[..6], [16, 32, 64, 128, 256, 256]);
        // 4 ms for each file: half of the 664 ms of a small part is 83 files.
        let parts = sizes(600, 4., 5000);
        assert_eq!(parts[..3], [16, 32, 64]);
        let (_, full) = parts[3..].split_last().unwrap();
        assert!(full.iter().all(|n| (98..=99).contains(n)), "{parts:?}");
        // All the time goes to the files, or a small part is already near the limit.
        assert!(sizes(0, 40., 5000)[2..].iter().all(|&n| n <= 24));
        assert!(sizes(2300, 0., 5000).iter().all(|&n| n <= 16));
    }
    #[test]
    fn a_failed_call_is_asked_again_in_small_parts_only() {
        let mut paths = Paths::default();
        let queue: Vec<_> = (0..200).map(|i| paths.intern(&format!("{i}.js"))).collect();
        let (second, limit) = (Duration::from_secs(1), Duration::from_secs(5));
        let mut pace = Pace::default();
        for n in [16, 32] {
            pace.answered(n, second, limit);
        }
        assert_eq!(pace.take(&queue, &paths), 64);
        pace.failed(64);
        for _ in 0..4 {
            assert_eq!(pace.take(&queue, &paths), 16);
            pace.answered(16, second, limit);
        }
        assert_eq!(pace.take(&queue, &paths), 32);
    }
    #[test]
    fn the_names_of_a_part_fit_one_command_line() {
        let mut paths = Paths::default();
        let long = "d/".repeat(1000);
        let names = (0..200).map(|i| format!("{long}{i}.js"));
        let queue: Vec<_> = names.map(|n| paths.intern(&n)).collect();
        let pace = Pace {
            next: 200,
            ..Default::default()
        };
        assert_eq!(pace.take(&queue, &paths), 65);
    }
}

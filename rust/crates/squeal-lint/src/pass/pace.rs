//! How many files one backlog part takes (032-1209). A tool that starts anew for
//! every call pays its start and its plugins again for each part. So a part grows
//! by what the calls here took, but an edit waits for the running part: one call
//! should take at most half longer than one for `PART_FILES` did.
//!
//! A part is always a whole number of groups of `PART_FILES` places in the queue,
//! whatever became of the file in a place. So a bad file spoils the same group as
//! without any growth, and as many runs fail.
use super::*;
use std::time::Duration;

/// A part of an edit, and one group of a backlog.
pub(super) const PART_FILES: usize = 16;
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
    /// Places at the front of the queue that go in single groups.
    single: usize,
    /// So many of them after a larger call that took too long. It doubles, for a
    /// busy machine is over soon, but slow files stay slow.
    hold: usize,
}
impl Pace {
    /// Places of the queue in the next part.
    pub fn take(&self, queue: &[Id], paths: &Paths) -> usize {
        if self.single > 0 || self.next <= PART_FILES {
            return PART_FILES;
        }
        let mut bytes = 0;
        let fits = queue.iter().take(self.next).take_while(|&&id| {
            bytes += paths.name(id).len() + 1;
            bytes <= MOST_BYTES
        });
        let fits = fits.count();
        if fits == queue.len() {
            return fits.max(PART_FILES);
        }
        groups(fits)
    }
    /// One call answered. `limit` is the time after which the tool is ended.
    pub fn answered(&mut self, files: usize, took: Duration, limit: Duration) {
        if files < PART_FILES {
            return; // It says nothing about a full group.
        }
        if files == PART_FILES || took < self.base {
            self.base = took;
        }
        let each =
            (took - self.base).as_secs_f64() / files.saturating_sub(PART_FILES).max(1) as f64;
        let room = self.base.as_secs_f64() / 2.;
        let fit = PART_FILES + (room / each).min(MOST_FILES as f64) as usize;
        self.next = groups(fit.min(files * 2).min(MOST_FILES));
        // A third of the limit stays free.
        if self.base * 9 > limit * 4 {
            self.next = PART_FILES;
        }
        if files > PART_FILES {
            let long = self.next == PART_FILES;
            self.hold = usize::from(long) * (self.hold * 2).clamp(PART_FILES * 2, MOST_FILES);
            self.single = self.hold;
        }
    }
    /// No file of this part has an answer. Its groups are asked one by one.
    pub fn failed(&mut self, places: usize) {
        self.single = places;
        self.next = PART_FILES;
    }
    /// So many places left the front of the queue.
    pub fn settled(&mut self, places: usize) {
        self.single = self.single.saturating_sub(places);
    }
}
/// Whole groups only, and at least one.
fn groups(files: usize) -> usize {
    (files / PART_FILES).max(1) * PART_FILES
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
            pace.settled(n);
            sizes.push(n);
            left = &left[n..];
        }
        sizes
    }

    #[test]
    fn a_slow_start_makes_parts_large_and_no_call_much_longer() {
        assert_eq!(sizes(600, 0., 5000)[..6], [16, 32, 64, 128, 256, 256]);
        // 4 ms for each file: half of the 664 ms of one group is 83 files.
        let parts = sizes(600, 4., 5000);
        assert_eq!(parts[..3], [16, 32, 64]);
        let (_, full) = parts[3..].split_last().unwrap();
        assert!(full.iter().all(|n| *n == 96), "{parts:?}");
        // All the time goes to the files: only now and then a try.
        let tried = sizes(0, 40., 5000).iter().filter(|&&n| n == 32).count();
        assert!((2..=18).contains(&tried), "{tried}");
        // Or one group is already near the limit.
        assert!(sizes(2300, 0., 5000).iter().all(|&n| n <= 16));
    }
    #[test]
    fn a_failed_part_is_asked_again_in_single_groups_only() {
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
            pace.settled(16);
        }
        assert_eq!(pace.take(&queue, &paths), 32);
    }
    #[test]
    fn a_part_is_whole_groups_that_fit_one_command_line() {
        let mut paths = Paths::default();
        let long = "d/".repeat(1000);
        let names = (0..200).map(|i| format!("{long}{i}.js"));
        let queue: Vec<_> = names.map(|n| paths.intern(&n)).collect();
        let pace = Pace {
            next: 200,
            ..Default::default()
        };
        assert_eq!(pace.take(&queue, &paths), 64);
        assert_eq!(pace.take(&queue[..37], &paths), 37);
    }
}

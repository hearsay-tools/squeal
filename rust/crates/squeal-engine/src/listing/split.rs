//! 032-1076. The three long parts of a look read thousands of names one after
//! the other: the files, the listed folders, and the folders again at the end.
//! Each part is split over a few threads here. The parts still come one after
//! the other, so what a look proves is as before: each read began after the
//! look did, and the folders are compared last.
use std::{num::NonZero, thread};

/// Fewer names than this are not worth another thread: they take some
/// milliseconds, and a thread takes about a tenth of one.
const NAMES: usize = 1_000;

/// How many threads a look may use, this one included.
#[derive(Clone, Copy)]
pub(super) struct Threads(NonZero<usize>);

impl Threads {
    pub fn new(most: usize) -> Self {
        Self(NonZero::new(most).unwrap_or(NonZero::<usize>::MIN))
    }

    /// `one` for each part of `items`, in their order. One part, on this
    /// thread, if there are few.
    pub fn each<T: Sync, R: Send>(self, items: &[T], one: impl Fn(&[T]) -> R + Sync) -> Vec<R> {
        let parts = self.0.get().min(items.len() / NAMES).max(1);
        let mut chunks = items.chunks(items.len().div_ceil(parts).max(1));
        let first = chunks.next().unwrap_or(&[]);
        thread::scope(|scope| {
            let others: Vec<_> = chunks.map(|part| scope.spawn(|| one(part))).collect();
            let mut found = vec![one(first)];
            for part in others {
                found.push(part.join().unwrap_or_else(|e| std::panic::resume_unwind(e)));
            }
            found
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_come_back_in_order_and_few_names_stay_here() {
        for (names, threads, parts) in [
            (0, 4, 1),
            (1, 4, 1),
            (1_999, 4, 1),
            (2_000, 4, 2),
            (9_001, 4, 4),
            (9_001, 0, 1),
        ] {
            let all: Vec<_> = (0..names).collect();
            let here = thread::current().id();
            let found = Threads::new(threads)
                .each(&all, |part| (part.to_vec(), thread::current().id() == here));
            assert_eq!(found.len(), parts, "{names} {threads}");
            assert_eq!(found.iter().filter(|f| f.1).count(), 1);
            let same: Vec<_> = found.into_iter().flat_map(|f| f.0).collect();
            assert_eq!(same, all);
        }
    }
}

//! 032-1013. Which names that a run asked for never came while it ran? The run
//! cannot say it itself: its report names no read of a shell, of native code or
//! of a process that was killed. The watch can, whoever reads and whoever writes.
use super::*;
use crate::revision::Content;
use squeal_watch::Watch;

impl Launch {
    /// Call when the run has ended, before its result is judged. A name counts
    /// if nothing had it at launch and it never came. An error is no proof.
    pub fn watched(&mut self, ledger: &Ledger, rows: &[Value], watch: &mut Watch) {
        if self.there.is_some() {
            return; // the watch is not told of the names there
        }
        let absent = |p: &&str| {
            let id = ledger.paths().lookup(p.as_bytes());
            id.is_none_or(|id| matches!(ledger.hash(id), Content::Absent | Content::Unknown))
        };
        let names = rows.iter().flat_map(|row| strings(row, "paths"));
        let names: HashSet<_> = names.filter(absent).collect();
        if names.is_empty() {
            return;
        }
        let Ok(stood) = Stood::new(ledger, self) else {
            return;
        };
        let read = self.read.iter();
        let marks: HashMap<_, _> = read.map(|f| (f.rel.as_path(), f.mark)).collect();
        // The topmost part that is missing stands for all that is below it.
        let top = |p: &&str| {
            validate(p.as_bytes()).ok()?;
            let top = stood.missing(Path::new(p))?;
            let mark = (*marks.get(top.parent()?)?)?;
            Some((p.to_string(), top, mark))
        };
        let tops: Vec<_> = names.iter().filter_map(top).collect();
        let never = watch.never(tops.iter().map(|(_, top, mark)| (top.clone(), *mark)));
        let tops = tops.into_iter().filter(|(_, top, _)| never.contains(top));
        self.never = tops.map(|(p, ..)| p).collect();
    }

    /// Names that never came, and that nothing has now, reached without a link.
    pub fn never<'a>(&self, names: impl Iterator<Item = &'a str>) -> HashSet<&'a str> {
        let mut names = names.filter(|p| self.never.contains(*p)).peekable();
        if names.peek().is_none() {
            return HashSet::new();
        }
        let Ok(root) = Root::open(&self.root) else {
            return HashSet::new();
        };
        names
            .filter(|p| matches!(root.inspect(Path::new(p)), Ok(Entry::Missing)))
            .collect()
    }

    /// The oldest moment that `watched` asks about.
    pub fn mark(&self) -> Option<u64> {
        self.read.iter().filter_map(|f| f.mark).min()
    }
}

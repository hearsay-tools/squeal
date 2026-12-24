//! News that a hook had and did not tell. For the daemon's log, never for an
//! agent (032-577).
use squeal_store::repos::TestFileRef;

pub(crate) struct Held {
    files: usize,
    first: String,
    why: &'static str,
}
impl Held {
    /// None without a file.
    pub fn of<'a>(files: impl Iterator<Item = &'a TestFileRef>, why: &'static str) -> Option<Self> {
        let mut paths: Vec<_> = files.map(|f| f.path.as_str()).collect();
        paths.sort_unstable();
        paths.first().map(|first| Self {
            files: paths.len(),
            first: (*first).to_owned(),
            why,
        })
    }
    /// Whether it had news at all is not known.
    pub fn unnamed(why: &'static str) -> Self {
        Self {
            files: 0,
            first: String::new(),
            why,
        }
    }
}
impl std::fmt::Display for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.files {
            0 => write!(f, "{}", self.why),
            1 => write!(f, "{}: {}", self.first, self.why),
            n => write!(f, "{n} test files, first {}: {}", self.first, self.why),
        }
    }
}

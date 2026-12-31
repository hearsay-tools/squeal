//! 032-1272. The names in the folders that the keys have, as a start finds them
//! in the store. Until its first listing no engine knows which folders these
//! are, and git does not tell of a name that it ignores.
use super::{
    Listing,
    inspect::Root,
    views::{Directory, bare, directory, listing, look},
};
use crate::revision::Ledger;
use squeal_keys::digest::sha256_text;
use std::io;

/// Stands for the names in the worktree itself that git does not ignore.
const TOP: &str = "/";

/// The listing paths, sorted, and one digest of all that is in them.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Folders {
    pub paths: Vec<String>,
    pub names: String,
}

impl Folders {
    fn new(
        paths: Vec<String>,
        names: impl Fn(&str) -> io::Result<Option<String>>,
    ) -> io::Result<Self> {
        let mut all = String::new();
        for path in &paths {
            // A folder that cannot be listed has no names, and stays so.
            let names = names(path)?;
            all.push_str(&format!("{path}\0{}\n", names.as_deref().unwrap_or("")));
        }
        let names = sha256_text(&all);
        Ok(Self { paths, names })
    }
}

impl Listing {
    fn top_names(&self) -> Option<String> {
        self.top.stamp.names.as_deref().map(str::to_owned)
    }

    /// As the keys have them, which the last look compared with the disk.
    pub(crate) fn folders(
        &self,
        ledger: &Ledger,
        dirs: impl Iterator<Item = Directory>,
        top: bool,
    ) -> io::Result<Folders> {
        let paths = dirs.map(|dir| Ok(listing(bare(ledger, dir)?)));
        let mut paths = paths.collect::<io::Result<Vec<_>>>()?;
        paths.extend(top.then(|| TOP.to_owned()));
        paths.sort_unstable();
        Folders::new(paths, |path| {
            Ok(match path {
                TOP => self.top_names(),
                path => self.hash(ledger, path).map(str::to_owned),
            })
        })
    }

    /// Whether they have the same names now. An error is no yes.
    pub(crate) fn folders_stand(&self, then: &Folders) -> bool {
        let now = Root::open(&self.repo.root).and_then(|root| {
            Folders::new(then.paths.clone(), |path| {
                Ok(match path {
                    TOP => self.top_names(),
                    path => look(&root, directory(path)?)?.0.names().map(str::to_owned),
                })
            })
        });
        now.is_ok_and(|now| now == *then)
    }
}

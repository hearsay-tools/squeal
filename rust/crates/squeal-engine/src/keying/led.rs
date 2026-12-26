//! 032-1005. A runner names a module by its real path, so its walk does not say
//! that a link led there. Once the link leads elsewhere, or is gone, nothing in
//! the walk of before tells of it. The key would be one that names no link, and
//! a result from before a link counted can have that key.
//! So each link that ever led to a module of a test stays an input of the test.
//! It is held as a folder below the test file itself, which can never be there
//! (as the marks of `forget.rs`): the store keeps it as a listing, and it is in
//! the key also while the link is gone.
use super::{
    Directory,
    names::{Name, Names},
    observed::Reads,
};
use crate::revision::Ledger;
use std::io;

const LINK: &str = "/link:";

/// Is this the rest of such a name, behind the name of the test?
pub(super) fn names_link(rest: &[u8]) -> bool {
    rest.starts_with(LINK.as_bytes())
}

impl Reads {
    /// `links` lead to modules of `test` now. `inputs` gets them, those of
    /// before, and what stands for each in the key. `added` hears of new ones.
    pub fn lead(
        &mut self,
        ledger: &mut Ledger,
        table: &mut Names,
        test: &str,
        links: &[Name],
        inputs: &mut Vec<Name>,
        mut added: impl FnMut(Directory),
    ) -> io::Result<()> {
        for &link in links {
            let id = Some(ledger.intern(format!("{test}{LINK}{}", table.text(link)).as_bytes())?);
            if self.directories.insert(id) {
                added(id);
            }
        }
        for id in self.directories.iter().flatten() {
            let folder = super::path(ledger, id)?;
            let rest = folder.strip_prefix(test);
            if let Some(link) = rest.and_then(|rest| rest.strip_prefix(LINK)) {
                inputs.push(table.add(link)?);
                inputs.push(table.add(&format!("{folder}/"))?);
            }
        }
        Ok(())
    }
}

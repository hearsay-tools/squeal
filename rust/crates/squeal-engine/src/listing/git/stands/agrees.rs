//! Tests ask git as well each time, and stop where it says something else.
use super::*;

const ASKS_TOO: bool = cfg!(debug_assertions);

impl crate::listing::Listing {
    /// Whether git says the same. A test stops if it does not, and all that the
    /// answer rests on is still as it was.
    pub(super) fn agrees(
        &self,
        members: &Membership,
        others: &[u8],
        base: &Base,
        mut look: impl FnMut() -> bool,
    ) -> io::Result<bool> {
        if !ASKS_TOO {
            return Ok(true);
        }
        let git = || self.repo.tree()?.raw_status(false).map(|a| a.out);
        let said = git()?;
        if said == members.status {
            return Ok(true);
        }
        let tracked = [self.repo.tree()?.tracked_status()?.as_slice(), others].concat();
        let still = *base == self.base()? && members.status == tracked && git()? == said && look();
        let text = |raw: &[u8]| String::from_utf8_lossy(raw).replace('\0', "\n");
        assert!(
            !still,
            "032-1422: git status says\n{}\nand it was taken to say\n{}",
            text(&said),
            text(&members.status)
        );
        Ok(false)
    }
}

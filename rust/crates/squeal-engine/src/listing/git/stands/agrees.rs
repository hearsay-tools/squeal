//! Tests ask git as well each time, and stop where it says something else. They
//! ask the machine's own, so a test that counts or holds the calls of the
//! configured one sees what Squeal asks without this.
use super::*;

const ASKS_TOO: bool = cfg!(debug_assertions);

/// As the look read it at its start.
type Base = (Option<Index>, Option<IgnoreLists>, Option<Settings>);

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
        let git = || -> io::Result<_> {
            let git = Path::new("/usr/bin/git");
            Ok(Tree {
                git,
                ..self.repo.tree()?
            })
        };
        let said = git()?.raw_status(false)?.out;
        if said == members.status {
            return Ok(true);
        }
        let tracked = [git()?.tracked_status()?.as_slice(), others].concat();
        let still = *base
            == (
                index(&self.repo.root),
                self.ignore_lists(),
                self.repo.settings()?,
            )
            && members.status == tracked
            && git()?.raw_status(false)?.out == said
            && look();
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

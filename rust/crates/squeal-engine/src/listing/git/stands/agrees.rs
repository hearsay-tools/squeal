//! Tests ask git as well each time, and stop where it says something else. They
//! ask the machine's own, so a test that counts or holds the calls of the
//! configured one sees what Squeal asks without this.
use super::*;

const ASKS_TOO: bool = true;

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
        note(
            &self.repo.root,
            &if still {
                let (said, taken) = (text(&said), text(&members.status));
                let (a, b): (Vec<_>, Vec<_>) = (said.lines().collect(), taken.lines().collect());
                let only = |a: &[&str], b: &[&str]| -> Vec<String> {
                    a.iter().filter(|x| !b.contains(x)).take(3).map(|x| x.to_string()).collect()
                };
                format!("DIFFERS git {:?} taken {:?}", only(&a, &b), only(&b, &a))
            } else {
                "moved-meanwhile".to_string()
            },
        );
        Ok(false)
    }
}

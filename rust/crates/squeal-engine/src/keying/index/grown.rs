//! 032-1343. Another worktree's run adds a name to the list of a test, so its
//! key moves here too, though nothing was edited. A result at the key of before
//! says nothing about the new names. What proves the rest is that key itself.
use super::*;
use crate::revision::Content;
use squeal_keys::check_key::{TestFile, encode_segment, key_from_segments};

impl FileKey {
    /// The files that alone make this key differ from
    /// `old`, which had `inputs`. None if something else differs as well, or if
    /// it cannot be told: each key is made again here, of files and listings
    /// only. Before inventory ack, like `closure_paths`.
    pub(crate) fn grown(
        &self,
        ledger: &Ledger,
        environment: &str,
        file: &TestFileRef,
        old: &str,
        inputs: &[PathId],
    ) -> Option<Vec<PathId>> {
        if self.outside.is_some() || self.closure.is_empty() {
            return None;
        }
        let (mut all, mut before, mut added) = (vec![], vec![], vec![]);
        for entry in self.closure.iter() {
            let name = name(ledger, entry).ok()?;
            let hash = match entry {
                ClosurePath::File(id) => match ledger.hash(*id) {
                    Content::Present(hash) => {
                        if inputs.binary_search(id).is_err() {
                            added.push(*id);
                            all.push(encode_segment(&name, Some(hash)));
                            continue;
                        }
                        Some(hash)
                    }
                    Content::Absent => None,
                    Content::Unknown => return None,
                },
                ClosurePath::Listing(dir) => {
                    let listed = self.listings.iter().find(|(of, _)| of == dir);
                    Some(listed?.1.as_str())
                }
                // Each has more in its segment than is kept here.
                _ => return None,
            };
            let segment = encode_segment(&name, hash);
            all.push(segment.clone());
            before.push(segment);
        }
        let key = |segments: &[String]| {
            let test = TestFile {
                project: &file.project,
                path: &file.path,
            };
            key_from_segments(
                environment,
                test,
                segments,
                &self.dependencies,
                &self.runtime,
            )
        };
        (!added.is_empty() && key(&before) == old && key(&all) == self.key).then_some(added)
    }
}

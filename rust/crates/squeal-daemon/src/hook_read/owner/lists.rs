//! Which lists of inputs the words of one hook come from, and their texts.
use crate::sql_budget::{WALK_HASH_BYTES, hash_text};
use rusqlite::{Result, Row, Transaction};
use sha2::{Digest, Sha256};
use squeal_store::repos::TestFileRef;

/// Decided by what reads the lists, never by what the message says in the end.
pub(super) enum Lists {
    /// The text of each was read, also where nothing was found in it.
    Read(Vec<Walk>),
    /// Only those of `of`, so no other text can change a word of the message.
    /// `had`: which files have one. In a used store all texts are 74 MB (032-706).
    Few {
        had: Vec<bool>,
        of: Vec<(TestFileRef, Walk)>,
    },
}

pub(super) enum Walk {
    /// Published under this worktree's key: its exact text.
    Trusted([u8; 32]),
    /// Published under another key, so it says nothing of this worktree.
    Foreign,
    /// Its publisher has no key now: an edit of the peer is not listed yet.
    Unkeyed([u8; 32]),
    Absent,
}

impl Lists {
    pub fn same(&self, now: &Self, passes: impl Fn(&Walk, &Walk) -> bool) -> bool {
        let same = |a: &Walk, b: &Walk| a.trusted() == b.trusted() || passes(a, b);
        match (self, now) {
            (Self::Read(read), Self::Read(now)) => {
                read.len() == now.len() && read.iter().zip(now).all(|(a, b)| same(a, b))
            }
            (Self::Few { had, of }, Self::Few { had: have, of: now }) => {
                had == have
                    && of.len() == now.len()
                    && (of.iter().zip(now)).all(|((f, a), (g, b))| f == g && same(a, b))
            }
            _ => false,
        }
    }

    /// Nothing where all were read.
    pub fn add<'a>(
        &mut self,
        tx: &Transaction<'_>,
        wt: &str,
        files: impl Iterator<Item = &'a TestFileRef>,
    ) -> Result<()> {
        let Lists::Few { of, .. } = self else {
            return Ok(());
        };
        let mut q = tx.prepare(
            "SELECT k.key,t.closure_paths,t.updated_by,p.key
            FROM test_file_keys k LEFT JOIN test_files t USING(project,path)
            LEFT JOIN main.test_file_keys p ON p.worktree_id=t.updated_by AND p.project=t.project AND p.path=t.path
            WHERE k.worktree_id=?1 AND k.project=?2 AND k.path=?3",
        )?;
        let mut left = WALK_HASH_BYTES;
        for file in files {
            let mut rows = q.query((wt, &file.project, &file.path))?;
            let walk = match rows.next()? {
                Some(row) => {
                    let key = row.get_ref(0)?.as_str_or_null()?;
                    Walk::of(row, 1, wt, key, &mut left)?
                }
                None => Walk::Absent,
            };
            of.push((file.clone(), walk));
        }
        Ok(())
    }
}

impl Walk {
    /// Of a row with the text, its publisher and the key of that one, from
    /// column `at`. `key` is the one of this worktree.
    pub fn of(
        row: &Row<'_>,
        at: usize,
        wt: &str,
        key: Option<&str>,
        left: &mut usize,
    ) -> Result<Self> {
        let owner = row.get_ref(at + 1)?.as_str_or_null()?;
        let peer = row.get_ref(at + 2)?.as_str_or_null()?;
        let mut hash = || -> Result<[u8; 32]> {
            let mut digest = Sha256::new();
            hash_text(&mut digest, left, Some(row.get_ref(at)?.as_str()?))?;
            Ok(digest.finalize().into())
        };
        Ok(match (key, owner, peer) {
            (None, ..) => Self::Absent,
            (_, owner, peer) if owner == Some(wt) || peer == key => Self::Trusted(hash()?),
            (_, _, Some(_)) => Self::Foreign,
            (_, Some(_), None) => Self::Unkeyed(hash()?),
            _ => Self::Absent,
        })
    }

    pub fn trusted(&self) -> Option<&[u8; 32]> {
        match self {
            Self::Trusted(text) => Some(text),
            _ => None,
        }
    }
}

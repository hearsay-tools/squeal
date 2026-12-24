//! 032-613: packages that are a link to a folder outside the worktree (npm
//! `file:` and `npm link`, pnpm `link:`). The lockfile names the folder, not
//! what is in it, and no source of this worktree covers it.
use super::{Copied, Install, InstallSource, find, read_install};
use crate::digest::sha256_text;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::io;
use std::rc::Rc;

/// What one folder adds: its files and its own install. Then the folders that
/// the install there links to.
type Piece = (String, Rc<Vec<String>>);

/// The pieces of one read of an install, by folder. Many packages can link to
/// the same folders.
#[derive(Default, Clone)]
pub(super) struct Linked {
    pieces: Rc<RefCell<HashMap<String, Piece>>>,
    /// Set while the install of a linked folder is read: its own links are
    /// folders of the same set, not part of its fingerprint.
    next: Option<Rc<RefCell<Vec<String>>>>,
}

impl Install<'_> {
    /// `path` is where a package is installed, and `id` the lockfile's name
    /// for it. Any package that does not lead out of the worktree adds nothing.
    pub(super) fn link(&self, copied: &mut Copied, id: &str, path: &str) -> io::Result<()> {
        let own = self.path("node_modules/");
        self.source.linked(&self.path(path), &mut |dir, outside| {
            if let Some(next) = &self.linked.next {
                // pnpm's own links stay in its store.
                if !dir.starts_with(&own) {
                    next.borrow_mut().push(dir.to_owned());
                }
                return Ok(());
            }
            copied.set(id, self.linked.digest(outside, dir)?);
            Ok(())
        })
    }
}

impl Linked {
    /// The folder and all that its install links to, each folder once. The
    /// place of a folder is in no digest.
    fn digest(&self, outside: &dyn InstallSource, dir: &str) -> io::Result<String> {
        let mut seen = BTreeSet::new();
        let mut pieces = vec![];
        let mut stack = vec![dir.to_owned()];
        while let Some(dir) = stack.pop() {
            if !seen.insert(dir.clone()) {
                continue;
            }
            let known = self.pieces.borrow().get(&dir).cloned();
            let (piece, next) = match known {
                Some(known) => known,
                None => {
                    let read = Self::piece(outside, &dir)?;
                    self.pieces.borrow_mut().insert(dir, read.clone());
                    read
                }
            };
            pieces.push(piece);
            stack.extend(next.iter().cloned());
        }
        pieces[1..].sort();
        Ok(sha256_text(&pieces.join("\0")))
    }

    fn piece(outside: &dyn InstallSource, dir: &str) -> io::Result<Piece> {
        let next = Rc::default();
        let linked = Self {
            next: Some(Rc::clone(&next)),
            ..Self::default()
        };
        let files = outside.folder(dir)?;
        let install = read_install(outside, find(outside, dir)?.as_ref(), linked)?;
        let next = Rc::new(next.take());
        Ok((format!("{files}\0{}", install.fingerprint), next))
    }
}

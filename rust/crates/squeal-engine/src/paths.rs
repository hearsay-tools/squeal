//! A worktree's interned git names. Never round-trip names through lossy UTF-8.

use squeal_keys::js::compare_utf16;
use std::{cmp::Ordering, collections::HashMap, io, sync::Arc};

/// Valid only within the issuing table. Numeric order is not path order.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct PathId(u32);

impl PathId {
    pub(crate) fn slot(self) -> u32 {
        self.0
    }

    fn at(index: usize) -> io::Result<Self> {
        u32::try_from(index)
            .map(Self)
            .map_err(|_| io::Error::other("worktree path table exhausted"))
    }
}

/// One copy of the bytes per name. Ids are never recycled within a registration.
#[derive(Default)]
pub struct PathTable {
    names: Vec<Arc<[u8]>>,
    ids: HashMap<Arc<[u8]>, PathId>,
}

impl PathTable {
    #[track_caller]
    pub fn intern(&mut self, name: &[u8]) -> io::Result<PathId> {
        if let Some(id) = self.lookup(name) {
            return Ok(id);
        }
        validate(name)?;
        let id = PathId::at(self.names.len())?;
        let name: Arc<[u8]> = name.into();
        self.names.push(name.clone());
        self.ids.insert(name, id);
        Ok(id)
    }

    pub fn lookup(&self, name: &[u8]) -> Option<PathId> {
        self.ids.get(name).copied()
    }

    pub fn resolve(&self, id: PathId) -> Option<&[u8]> {
        self.names.get(id.0 as usize).map(AsRef::as_ref)
    }

    pub fn require(&self, id: PathId) -> io::Result<&[u8]> {
        self.resolve(id)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, format!("unknown {id:?}")))
    }
}

/// Can a path in a worktree have this name?
#[track_caller]
pub fn validate(name: &[u8]) -> io::Result<()> {
    if name.contains(&0)
        || name
            .split(|&b| b == b'/')
            .any(|part| matches!(part, b"" | b"." | b".."))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "expected a relative git name, got {:?} at {}",
                String::from_utf8_lossy(name),
                std::panic::Location::caller()
            ),
        ));
    }
    Ok(())
}

/// Names outside the JS domain follow all JS names, in byte order.
pub fn compare(a: &[u8], b: &[u8]) -> Ordering {
    match (str::from_utf8(a), str::from_utf8(b)) {
        (Ok(a), Ok(b)) => compare_utf16(a, b),
        (Ok(_), Err(_)) => Ordering::Less,
        (Err(_), Ok(_)) => Ordering::Greater,
        (Err(_), Err(_)) => a.cmp(b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cannot_wrap_into_an_existing_id() {
        assert_eq!(PathId::at(u32::MAX as usize).unwrap(), PathId(u32::MAX));
        assert!(PathId::at(u32::MAX as usize + 1).is_err());
    }

    #[test]
    fn js_then_raw() {
        assert_eq!(
            compare("😀".as_bytes(), "\u{e000}".as_bytes()),
            Ordering::Less
        );
        assert_eq!(compare("�".as_bytes(), b"\xfe"), Ordering::Less);
        assert_eq!(compare(b"\xff", b"\xfe"), Ordering::Greater);
    }
}

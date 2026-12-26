use super::{DiskInstall, HashMap, Inputs, InstallSource, PathId, invalid, io, sums};
use crate::keying::Imports;
use squeal_keys::{
    digest::sha1_hex,
    files::{ObjectFormat, blob_hash},
};
use squeal_wire::runner::FileImports;
use std::sync::Arc;

impl Inputs<'_> {
    pub(super) fn verify(&self, source: &DiskInstall, name: &str) -> io::Result<String> {
        // Written since the last pass, which is no defect: the next one sees it.
        let stale = || {
            let reason = format!("unverified bytes for {name}");
            io::Error::new(io::ErrorKind::WouldBlock, reason)
        };
        let hash = self.hash(name)?.ok_or_else(stale)?;
        // The times of the file prove its bytes only as they are now, on the
        // disk. The ledger's are those of the last look.
        let id = self.ledger.paths().lookup(name.as_bytes());
        let known = id.and_then(|id| Some((id, self.ledger.record(id)?)));
        let stat = source.stat(name)?;
        let known = known.filter(|(_, record)| stat == Some(record.stat));
        if let Some(sha1) = known.and_then(|(id, record)| self.sums.get(id, record)) {
            return Ok(sha1);
        }
        let at = sums::now();
        #[cfg(test)]
        sums::tests::READ.set(sums::tests::READ.get() + 1);
        let bytes = source.read(name)?.ok_or_else(stale)?;
        let format = if hash.len() == 40 {
            ObjectFormat::Sha1
        } else {
            ObjectFormat::Sha256
        };
        if blob_hash(&bytes, format) != hash {
            return Err(stale());
        }
        let sha1 = sha1_hex(&[&bytes]);
        if let Some((id, record)) = known.filter(|(_, record)| sums::settled(record, at))
            && source.stat(name)? == stat
        {
            self.sums.keep(id, record, &sha1);
        }
        Ok(sha1)
    }
    /// The bytes are the ones that `reported` was read from.
    pub(super) fn imports(
        &self,
        source: &DiskInstall,
        reported: &Option<Vec<Arc<FileImports>>>,
        imports: &Option<Vec<Arc<Imports>>>,
        hashes: &mut HashMap<PathId, String>,
    ) -> io::Result<()> {
        for (row, ids) in reported.iter().flatten().zip(imports.iter().flatten()) {
            let id = ids.path;
            // No key rests on it, so its bytes need no proof.
            if self.beyond.contains(&id) {
                continue;
            }
            if let std::collections::hash_map::Entry::Vacant(slot) = hashes.entry(id) {
                slot.insert(self.verify(source, &row.path)?);
            }
            if hashes[&id] != row.sha1 {
                return Err(invalid(format!("stale import graph for {}", row.path)));
            }
        }
        Ok(())
    }
}

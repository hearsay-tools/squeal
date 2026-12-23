use super::{DiskInstall, HashMap, Inputs, InstallSource, PathId, invalid, io};
use crate::keying::Imports;
use squeal_keys::{
    digest::sha1_hex,
    files::{ObjectFormat, blob_hash},
};
use squeal_wire::runner::FileImports;

impl Inputs<'_> {
    pub(super) fn verify(&self, source: &DiskInstall, name: &str) -> io::Result<String> {
        // Written since the last pass, which is no defect: the next one sees it.
        let stale = || {
            let reason = format!("unverified bytes for {name}");
            io::Error::new(io::ErrorKind::WouldBlock, reason)
        };
        let hash = self.hash(name)?.ok_or_else(stale)?;
        let bytes = source.read(name)?.ok_or_else(stale)?;
        let format = if hash.len() == 40 {
            ObjectFormat::Sha1
        } else {
            ObjectFormat::Sha256
        };
        if blob_hash(&bytes, format) != hash {
            return Err(stale());
        }
        Ok(sha1_hex(&[&bytes]))
    }
    /// The bytes are the ones that `reported` was read from.
    pub(super) fn imports(
        &self,
        source: &DiskInstall,
        reported: &Option<Vec<FileImports>>,
        imports: &Option<Vec<Imports>>,
        hashes: &mut HashMap<PathId, String>,
    ) -> io::Result<()> {
        for (row, ids) in reported.iter().flatten().zip(imports.iter().flatten()) {
            let id = ids.path;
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

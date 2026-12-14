use super::{DiskInstall, HashMap, Inputs, InstallSource, PathId, invalid, io};
use crate::keying::Imports;
use squeal_keys::{
    digest::sha1_hex,
    files::{ObjectFormat, blob_hash},
};
use squeal_wire::runner::FileImports;

impl Inputs<'_> {
    pub(super) fn verify(&self, source: &DiskInstall, name: &str) -> io::Result<String> {
        let stale = || invalid(format!("unverified bytes for {name}"));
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
    pub(super) fn imports(
        &self,
        source: &DiskInstall,
        imports: &Option<Vec<FileImports>>,
        hashes: &mut HashMap<PathId, String>,
    ) -> io::Result<Option<Vec<Imports>>> {
        let Some(imports) = imports else {
            return Ok(None);
        };
        let mut verified = vec![];
        for row in imports {
            let id = self.id(&row.path)?;
            if let std::collections::hash_map::Entry::Vacant(slot) = hashes.entry(id) {
                slot.insert(self.verify(source, &row.path)?);
            }
            if hashes[&id] != row.sha1 {
                return Err(invalid(format!("stale import graph for {}", row.path)));
            }
            let ids = |names: &[String]| {
                names
                    .iter()
                    .map(|p| self.id(p))
                    .collect::<io::Result<Vec<_>>>()
            };
            verified.push(Imports {
                path: id,
                static_paths: ids(&row.static_paths)?,
                dynamic: ids(&row.dynamic)?,
            });
        }
        Ok(Some(verified))
    }
}

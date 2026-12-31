//! The shared journal moves these two records with current. Never select a
//! previous program by sorting cache directories, or by its filename alone.
use super::{Change, Node, Node::*, Paths, Plan, Result, Target, digest, history};
use crate::update::{bundle::Bundle, release};
use std::path::Path;

const TARGET: &str = "rollback-target";
const PIN: &str = "rollback-pin";
const TS: &str = "0.1.812";
const INSTALLER: &str =
    "https://github.com/hearsay-tools/squeal/releases/latest/download/install.sh";

#[derive(PartialEq)]
pub(in crate::update) struct Rollback {
    current: Node,
    pub version: String,
    proof: String,
}

fn text(value: &str) -> Node {
    File(value.as_bytes().to_vec(), 0o600)
}

fn native_version(link: &Path) -> Result<&str> {
    link.strip_prefix("versions")?
        .to_str()
        .filter(|v| release::valid(v))
        .ok_or_else(|| "invalid current version".into())
}

// `squeal update --version` never goes back, so this is the way to a beta.
fn unclear(why: &str) -> Box<dyn std::error::Error> {
    format!(
        "cannot identify the previous beta: {why}. To go back to one that you choose, run these two:\n  \
         curl -fsSL {INSTALLER} | sh -s -- --uninstall\n  \
         curl -fsSL {INSTALLER} | sh -s -- --prerelease --version 0.2.0-beta.<number> --yes"
    )
    .into()
}

impl Paths {
    pub(in crate::update) fn rollback_target(&self) -> Result<Option<Rollback>> {
        let current = Node::read(&self.native.join("current"))?;
        let Link(link) = &current else {
            return Ok(None);
        };
        let from = native_version(link)?;
        if from.contains('-') {
            return Ok(None);
        }
        let record = Node::read(&self.native.join(TARGET))?;
        let (version, proof) = match &record {
            Missing => {
                let Some((v, h)) = self.beta_backup()? else {
                    return Ok(None);
                };
                (v, h)
            }
            File(bytes, _) if bytes == b"none" => {
                return Err("no retained previous Squeal installation".into());
            }
            File(bytes, _) => {
                let (version, proof) = std::str::from_utf8(bytes)?
                    .split_once(' ')
                    .ok_or("invalid rollback record")?;
                // Kept by a rollback, and no updater wrote one since. A beta
                // that came later can be the one that installed `from`.
                let (hash, kept) = proof.split_once(' ').unwrap_or((proof, ""));
                if !kept.is_empty()
                    && self
                        .betas()?
                        .iter()
                        .any(|b| !kept.split(',').any(|k| k == b))
                {
                    return Err(unclear(
                        "another beta was installed since the last rollback",
                    ));
                }
                if !release::valid(version) || from == version {
                    return Err("invalid rollback version".into());
                }
                release::forward(&Path::new("versions").join(version), from)?;
                (version.to_owned(), hash.to_owned())
            }
            Link(_) => return Err("invalid rollback record".into()),
        };
        Ok(Some(Rollback {
            current,
            version,
            proof,
        }))
    }

    // Released betas predate TARGET. A shell install tracks the bundle and
    // its checksums in installed. Only a single retained beta is unambiguous.
    fn beta_backup(&self) -> Result<Option<(String, String)>> {
        let bytes = match Node::read(&self.owned)? {
            File(bytes, _) => bytes,
            Missing => Vec::new(),
            Link(_) => return Err("unsafe installation inventory".into()),
        };
        let mut backup = None;
        for json in std::str::from_utf8(&bytes)?
            .lines()
            .filter_map(|s| s.strip_prefix("native "))
        {
            let entry = squeal_json::parse(json)?;
            if entry["bundle"].as_bool() != Some(true) {
                continue;
            }
            let path = Path::new(entry["path"].as_str().ok_or("invalid bundle path")?);
            let Some(version) = path
                .strip_prefix(self.native.join("versions"))
                .ok()
                .and_then(Path::to_str)
            else {
                continue;
            };
            if !version.starts_with("0.2.0-beta.") || !release::valid(version) {
                continue;
            }
            if backup.is_some() {
                return Err(unclear("multiple old beta bundles"));
            }
            let hash = entry["hashes"]["bundle.json"]
                .as_str()
                .ok_or("missing beta bundle checksum")?;
            backup = Some((version.to_owned(), hash.to_owned()));
        }
        let beta_count = self.betas()?.len();
        if beta_count > 1 || (beta_count == 1 && backup.is_none()) {
            return Err(unclear("no unique recorded checksum"));
        }
        Ok(backup)
    }

    fn betas(&self) -> Result<Vec<String>> {
        Ok(
            super::super::harness::children(&self.native.join("versions"))?
                .iter()
                .filter_map(|dir| dir.file_name()?.to_str())
                .filter(|name| name.starts_with("0.2.0-beta."))
                .map(str::to_owned)
                .collect(),
        )
    }

    pub(super) fn record_switch(
        &self,
        active: &Node,
        bundle: Option<&Bundle>,
        rollback: Option<&Rollback>,
        changes: &mut Vec<Change>,
    ) -> Result<()> {
        let mut put = |name: &str, after| -> Result<()> {
            let path = self.native.join(name);
            let before = Node::read(&path)?;
            if matches!(before, Link(_)) {
                return Err("unsafe rollback record".into());
            }
            changes.push(Change {
                path,
                before,
                after,
            });
            Ok(())
        };
        if let Some(target) = rollback {
            if self.rollback_target()?.as_ref() != Some(target) {
                return Err("rollback target changed during update".into());
            }
            put(PIN, text(&target.version))?;
            if target.version == TS {
                return Ok(());
            }
            // A second rollback must not reach an older cache or a TS
            // launcher from before the last native upgrade. A released beta
            // writes no target when it updates again, so its own stays. While
            // it is current nothing reads that.
            let kept = if target.version.starts_with("0.2.0-beta.") {
                let hash = target.proof.as_str();
                format!("{} {hash} {}", target.version, self.betas()?.join(","))
            } else {
                "none".into()
            };
            return put(TARGET, text(&kept));
        }
        put(PIN, Missing)?;
        // That beta was rolled back to TypeScript, not updated.
        if *active == Missing
            && matches!(Node::read(&self.native.join(TARGET))?, File(b, _) if b.starts_with(b"0.2.0-beta."))
        {
            put(TARGET, text("none"))?;
        }
        if let (Link(link), Some(bundle)) = (active, bundle) {
            let from = native_version(link)?;
            if !bundle.version.contains('-') && !from.starts_with("0.1.") && from != bundle.version
            {
                let File(bytes, _) = Node::read(&self.native.join(link).join("bundle.json"))?
                else {
                    return Err("previous bundle manifest missing".into());
                };
                put(TARGET, text(&format!("{from} {}", digest(&bytes))))?;
            }
        }
        Ok(())
    }

    /// Going back to another native version keeps the originals for a later
    /// one to TypeScript. The Pi and OpenCode folders of the version we leave
    /// are not used again: a file of the user in one goes back now, as the
    /// installer promises (032-1238). Without one the folder stays as it is,
    /// for the sessions that loaded it.
    pub(super) fn give_back(
        &self,
        plan: &mut Plan,
        originals: &history::Originals,
        from: &Path,
    ) -> Result<()> {
        let from = native_version(from)?;
        for name in ["pi", "opencode"] {
            let dir = self.data.join(name).join(from);
            let ours = || originals.iter().filter(|(path, _)| path.starts_with(&dir));
            if ours().any(|(_, (original, _))| *original != Missing) {
                plan.extend(ours().map(|(path, _)| (path.clone(), Target::Restore)));
            }
        }
        Ok(())
    }
}

impl Rollback {
    pub(in crate::update) fn verify(
        &self,
        paths: &Paths,
        source: &release::Source,
    ) -> Result<Option<Bundle>> {
        if self.version == TS {
            self.launcher(paths)?;
            return Ok(None);
        }
        Bundle::retained(
            &paths.native.join("versions").join(&self.version),
            &self.version,
            &self.proof,
            source,
        )
        .map(Some)
    }
    pub(super) fn launcher(&self, paths: &Paths) -> Result<Node> {
        paths.retained_launcher(&self.proof, &self.current)
    }
}

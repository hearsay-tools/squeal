//! Observations are per absolute test path, shared across Vitest projects.
use super::*;

pub(super) fn written_above(
    root: &Path,
    kept: &[String],
    written: &HashSet<String>,
) -> Vec<String> {
    let mut above = HashSet::new();
    for path in kept {
        for dir in Path::new(path).ancestors().skip(1) {
            if !dir.as_os_str().is_empty()
                && written.contains(root.join(dir).to_string_lossy().as_ref())
            {
                above.insert(dir.display().to_string());
            }
        }
    }
    sorted_unique(above)
}
#[derive(Default)]
pub(super) struct Reads {
    files: HashSet<String>,
    listed: HashSet<String>,
    recursive: HashSet<String>,
    written: HashSet<String>,
    direct: HashSet<String>,
    modules: HashSet<String>,
}
pub(super) fn read_all(dir: &Path) -> HashMap<String, Reads> {
    let mut out = HashMap::<String, Reads>::new();
    for name in names(dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n.ends_with(".ndjson"))
    {
        let Ok(raw) = read(&dir.join(name)) else {
            continue;
        };
        for line in raw.lines().filter_map(|s| parse(s).ok()) {
            let Some(t) = line["t"].as_str() else {
                continue;
            };
            let entry = out.entry(t.into()).or_default();
            for (key, values) in [
                ("f", &mut entry.files),
                ("l", &mut entry.listed),
                ("r", &mut entry.recursive),
                ("w", &mut entry.written),
                ("d", &mut entry.direct),
                ("m", &mut entry.modules),
            ] {
                values.extend(
                    strings(&line[key])
                        .filter(|p| !p.contains('\0'))
                        .map(str::to_owned),
                );
            }
            // 032-886: names that a load found missing are reads like `f`.
            entry.files.extend(
                strings(&line["a"])
                    .filter(|p| !p.contains('\0'))
                    .map(str::to_owned),
            );
        }
    }
    out
}
impl Reads {
    pub(super) fn observed(&self, root: &Path) -> Option<Value> {
        let relative = |set: &HashSet<String>, written: bool, files: bool| {
            sorted_unique(
                set.iter()
                    .filter(|s| self.written.contains(*s) == written)
                    .filter_map(|s| {
                        let p = project_path(root, s)?;
                        if files && p != ".git" && Path::new(s).is_dir() {
                            None
                        } else {
                            Some(p)
                        }
                    }),
            )
        };
        let files = relative(&self.files, false, true);
        let mut listed = relative(&self.listed, false, false);
        // 032-910: the worktree itself, as `observedInputs` names it (`inputs.ts`).
        if self.listed.contains(root.to_string_lossy().as_ref()) {
            listed.insert(0, String::new());
        }
        let rewritten = relative(&self.files, true, false);
        if files.is_empty() && listed.is_empty() && rewritten.is_empty() {
            return None;
        }
        let subset = |set: &HashSet<String>| {
            files
                .iter()
                .filter(|p| set.contains(root.join(p).to_string_lossy().as_ref()))
                .cloned()
                .collect()
        };
        let kept = files.iter().chain(&listed).cloned().collect::<Vec<_>>();
        let mut v = object! {"paths"=>&files,"directories"=>listed};
        nonempty(&mut v, "recursive", relative(&self.recursive, false, false));
        nonempty(&mut v, "written", written_above(root, &kept, &self.written));
        nonempty(&mut v, "rewritten", rewritten);
        nonempty(&mut v, "direct", subset(&self.direct));
        nonempty(&mut v, "modules", subset(&self.modules));
        Some(v)
    }
}

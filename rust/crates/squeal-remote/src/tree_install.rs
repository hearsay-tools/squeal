//! Spec 021 D10: installation from committed lockfiles, in manager precedence order.
pub const LOCKFILES: [&str; 6] = [
    "package-lock.json",
    "npm-shrinkwrap.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "bun.lock",
    "bun.lockb",
];
use crate::{
    blob_cache::installed_fingerprint,
    package_manager::{ManagerPlace, manager_env, read_json, remove, run_output},
    tree_wire::InstallAnswer,
};
use squeal_json::{JsString, Object, Value, object, to_string};
use std::{
    ffi::OsStr,
    fs,
    io::{self, Read},
    path::Path,
};

pub fn install_command(root: &Path, manifest: &Value) -> io::Result<String> {
    let managers = ["npm", "npm", "pnpm", "yarn", "bun", "bun"];
    let name = manifest["packageManager"]
        .as_js_str()
        .map(JsString::to_string_lossy);
    let declared = name
        .as_deref()
        .and_then(|s| s.split('@').next())
        .filter(|n| managers.contains(n));
    let mut chosen = None;
    for (lock, manager) in LOCKFILES.into_iter().zip(managers) {
        let mut head = vec![];
        let path = root.join(lock);
        if let Err(e) = fs::File::open(&path).and_then(|f| f.take(256).read_to_end(&mut head)) {
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound
                    | io::ErrorKind::NotADirectory
                    | io::ErrorKind::IsADirectory
            ) {
                continue;
            }
            return Err(io::Error::new(e.kind(), format!("{}: {e}", path.display())));
        }
        if chosen.is_none() || Some(manager) == declared {
            chosen = Some(match manager {
                "npm" => "npm ci".into(),
                "yarn" if !String::from_utf8_lossy(&head).contains("# yarn lockfile v1") => {
                    "yarn install --immutable".into()
                }
                _ => format!("{manager} install --frozen-lockfile"),
            });
        }
    }
    Ok(chosen.unwrap_or_else(|| format!("{} install", declared.unwrap_or("npm"))))
}

pub struct InstallPlace<'a> {
    pub manager: ManagerPlace<'a>,
    pub record: &'a Path,
    pub locks: &'a Object,
    pub keep_modules: bool,
    pub on_path: &'a mut dyn FnMut(&OsStr),
}

pub fn install_tree(mut place: InstallPlace<'_>) -> Result<InstallAnswer, JsString> {
    if place.locks.is_empty() {
        return Ok(InstallAnswer::default());
    }
    let root = place.manager.env.root();
    let modules = root.join("node_modules");
    let locks = Value::Object(place.locks.clone());
    let last = read_json(place.record);
    let same = to_string(&last["locks"]) == to_string(&locks)
        && last["modules"].as_bool() == Some(modules.exists());
    let fingerprint =
        || installed_fingerprint(root).map_err(|e| format!("{}: {e}", root.display()));
    let unchanged = same
        && last.get("installed").is_some()
        && last["installed"].as_str() == Some(&fingerprint()?);
    // Remove before selecting a manager: a stale local .bin must not win.
    if same && !unchanged && !place.keep_modules {
        remove(&modules).map_err(|e| format!("{}: {e}", modules.display()))?
    }
    let command =
        install_command(root, &read_json(&root.join("package.json"))).map_err(|e| e.to_string())?;
    let vars = manager_env(&command, &mut place.manager)?;
    (place.on_path)(&vars[OsStr::new("PATH")]);
    if unchanged {
        return Ok(InstallAnswer::default());
    }
    run_output(
        Path::new("sh"),
        &[OsStr::new("-c"), OsStr::new(&command)],
        root,
        &vars,
        &command,
        place.manager.output,
        place.manager.cancelled,
    )?;
    let made = object! {"locks"=>locks,"modules"=>modules.exists(),"installed"=>fingerprint()?};
    let part = place.record.with_added_extension("part");
    fs::write(&part, to_string(&made))
        .and_then(|()| fs::rename(&part, place.record))
        .map_err(|e| format!("{}: {e}", place.record.display()))?;
    Ok(InstallAnswer {
        ran: true,
        command: Some(command.into()),
        again: same,
    })
}

//! Container consent is separate from all setup defaults. No Docker commands here.
use super::*;
use squeal_hosts::container::ConsentSettings;
use squeal_json::object;
use squeal_store::layout::resolve_common_dir;
use squeal_worktree::WorktreeEnv;
use std::collections::BTreeMap;
fn common(root: &Path) -> PathBuf {
    resolve_common_dir(root)
        .ok()
        .flatten()
        .unwrap_or_else(|| root.into())
}
pub(super) fn read(tree: &WorktreeEnv, policy: &Value) -> (Vec<Value>, String) {
    let settings = ConsentSettings::load(tree);
    let base = common(tree.root());
    let path = settings.path.strip_prefix(tree.home()).map_or_else(
        |_| settings.path.display().to_string(),
        |p| format!("~/{}", p.display()),
    );
    let targets = fields(&policy["containers"])
        .collect::<BTreeMap<_, _>>()
        .into_iter()
        .map(|(name, t)| {
            let mut v = object! {"name"=>name,"image"=>s(&t["image"])};
            if let Some(n) = t.get("network") {
                insert(&mut v, "network", n.clone());
            }
            insert(
                &mut v,
                "consented",
                settings.allows(tree.root(), &base, name),
            );
            v
        })
        .collect();
    (targets, path)
}
pub(super) fn allow(args: &[String], io: &mut Io<'_>) -> Result<u8, String> {
    let mut targets = vec![];
    let mut compose = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let (k, v) = args::split(arg);
        if !matches!(k, "--allow-container" | "--compose-project") {
            return Err(format!("--allow-container goes alone, not with \"{arg}\""));
        }
        let v = v
            .or_else(|| args.next().map(String::as_str))
            .filter(|v| !v.is_empty())
            .ok_or_else(|| format!("{k} takes a value"))?;
        if k == "--allow-container" {
            targets.push(v);
        } else if compose.replace(v).is_some() {
            return Err("--compose-project is given once".into());
        }
    }
    if targets.is_empty() {
        return Err("--compose-project goes with --allow-container".into());
    }
    let Some(root) = root(io, "setup") else {
        return Ok(1);
    };
    let settings = ConsentSettings::load(&plan::tree(&root, io));
    match save(&root, &settings, &targets, compose) {
        Ok(key) => {
            let _ = writeln!(
                io.stdout,
                "Allowing containers lets Squeal run docker for this repository. Access to the Docker socket is root-equivalent on this host: whoever can use it can act as root here. Allow it only for a repository you trust.\nsqueal setup: allowed container target {} for {key} in {}",
                targets.join(", "),
                settings.path.display()
            );
            Ok(0)
        }
        Err((code, why)) => {
            let _ = writeln!(io.stderr, "squeal setup: {why}; nothing changed");
            Ok(code)
        }
    }
}
fn save(
    root: &Path,
    settings: &ConsentSettings,
    targets: &[&str],
    compose: Option<&str>,
) -> Result<String, (u8, String)> {
    if compose.is_some_and(|p| {
        p.starts_with('-') || p.chars().any(|c| c.is_control() || c.is_whitespace())
    }) {
        return Err((
            2,
            "--compose-project takes a name with no space or leading \"-\"".into(),
        ));
    }
    let policy = Value::Object(squeal_policy::load_policy(root).policy);
    let declared = fields(&policy["containers"]).collect::<BTreeMap<_, _>>();
    let unknown = targets
        .iter()
        .filter(|n| !declared.contains_key(**n))
        .map(|n| squeal_json::quote(n))
        .collect::<Vec<_>>();
    if !unknown.is_empty() {
        let has = if declared.is_empty() {
            "none".into()
        } else {
            declared.keys().copied().collect::<Vec<_>>().join(", ")
        };
        return Err((
            2,
            format!(
                "squeal.config.json declares no container target {} (it declares {has})",
                unknown.join(", ")
            ),
        ));
    }
    let path = &settings.path;
    let mut config = if path.exists() {
        read_json(path)
    } else {
        object! {}
    };
    if config.as_object().is_none() {
        return Err((
            1,
            format!(
                "cannot read {}: containers.json must hold a JSON object; fix it by hand",
                path.display()
            ),
        ));
    }
    let mut allow = config["allow"].as_object().cloned().unwrap_or_default();
    let mut key = root.display().to_string();
    if allow.get(&key).is_none()
        && let Some(url) = git(
            root,
            &["config", "--local", "--get-regexp", r"^remote\..*\.url$"],
        )
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once(' '))
        .map(|(_, v)| v)
        .find(|u| allow.get(u).is_some())
    {
        key = url.into();
    }
    let was = allow
        .get(&key)
        .filter(|_| {
            !settings
                .problems
                .iter()
                .any(|p| p.contains(&format!("allow[{key}]")))
        })
        .unwrap_or(&Value::Null);
    let compose = compose.or_else(|| was["composeProject"].as_str());
    let unfilled = targets
        .iter()
        .copied()
        .filter(|n| {
            let v = declared[n];
            [
                s(&v["image"]),
                was["networkOverride"]
                    .as_str()
                    .unwrap_or_else(|| s(&v["network"])),
            ]
            .iter()
            .any(|p| p.contains("{composeProject}"))
        })
        .collect::<Vec<_>>();
    if compose.is_none() && !unfilled.is_empty() {
        return Err((
            2,
            format!(
                "{} names {{composeProject}} in its image or network; add --compose-project <name>, the Compose project it runs under",
                unfilled.join(", ")
            ),
        ));
    }
    let mut selected = if yes(&was["enabled"]) {
        strings(&was["targets"])
    } else {
        vec![]
    };
    for t in targets {
        unique(&mut selected, *t);
    }
    let mut entry = object! {"enabled"=>true,"targets"=>if yes(&was["enabled"])&&was["targets"]=="all"{Value::from("all")}else{Value::from(selected)}};
    if let Some(c) = compose {
        insert(&mut entry, "composeProject", c);
    }
    if let Some(n) = was.get("networkOverride") {
        insert(&mut entry, "networkOverride", n.clone());
    }
    allow.insert(&key, entry);
    insert(&mut config, "allow", allow);
    fs::create_dir_all(path.parent().unwrap())
        .map_err(|e| (1, format!("cannot write {}: {e}", path.display())))?;
    write_file(path, &(to_string_pretty(&config) + "\n")).map_err(|e| (1, e))?;
    Ok(key)
}

use crate::{
    git_names::git,
    withheld::{items, number},
};
use squeal_json::{Object, Value, object};
use std::{
    env, fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
pub(crate) fn now() -> i64 {
    env::var("SQUEAL_TEST_NOW_MS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(wall)
}
pub(crate) fn wall() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
pub(crate) fn dist() -> PathBuf {
    if let Some(dir) = env::var_os("SQUEAL_CI_DIST") {
        let dir = PathBuf::from(dir);
        return dir.canonicalize().unwrap_or(dir);
    }
    if let Some(dir) = env::current_exe().ok().and_then(|exe| dist_for(&exe)) {
        return dir;
    }
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins/claude-code/dist");
    checkout.canonicalize().unwrap_or(checkout)
}
pub(crate) fn host_cli(dist: &Path) -> PathBuf {
    let native = dist.join("cli/runner-host.mjs");
    if native.is_file() {
        native
    } else {
        dist.join("cli/squeal.mjs")
    }
}
fn dist_for(exe: &Path) -> Option<PathBuf> {
    exe.ancestors()
        .skip(1)
        .take(3)
        .flat_map(|base| [base.to_owned(), base.join("dist")])
        .find(|path| host_cli(path).is_file())
}
pub(crate) struct Temp(pub PathBuf);
impl Temp {
    pub fn new() -> Result<Self, String> {
        let p = env::temp_dir()
            .canonicalize()
            .map_err(|e| e.to_string())?
            .join(format!(
                "squeal-ci-{}",
                super::uuid().map_err(|e| e.to_string())?
            ));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&p)
            .map_err(|e| e.to_string())?;
        Ok(Self(p))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("squeal ci: could not remove temporary files: {e}");
        }
    }
}
pub(crate) fn header(root: &Path, dirty: bool, now: i64) -> Result<Object, String> {
    let head = git(root, &["rev-parse", "--verify", "HEAD"]).ok();
    let dirty = dirty
        || !git(
            root,
            &[
                "--no-optional-locks",
                "status",
                "--porcelain=v1",
                "-z",
                "--untracked-files=normal",
                "--ignore-submodules=all",
            ],
        )?
        .is_empty();
    let named = |k| env::var(k).ok().filter(|s| !s.is_empty());
    let run = named("GITHUB_RUN_ID");
    let repo = named("GITHUB_REPOSITORY");
    let source = if run.is_none() && repo.is_none() {
        object! {"kind"=>"local"}
    } else {
        object! {"kind"=>"github","repository"=>repo,"runId"=>run,"ref"=>named("GITHUB_REF"),"event"=>named("GITHUB_EVENT_NAME"),"sha"=>named("GITHUB_SHA")}
    };
    let mut h = Object::new();
    h.insert("squealVersion", squeal_wire::BUNDLE_VERSION);
    h.insert("keyFormat", squeal_keys::environment::KEY_FORMAT_VERSION);
    h.insert("commit", head);
    h.insert("dirty", dirty);
    h.insert("createdAt", now);
    h.insert("source", source);
    Ok(h)
}
// Number.toFixed: an exact half step rounds up rather than to even.
fn fixed(x: f64, digits: usize) -> String {
    let half = (x * 2f64.powi(digits as i32)).fract() == 0.5;
    let value = if half { x.next_up() } else { x };
    format!("{value:.digits$}")
}
pub(crate) fn cost_text<'a>(parts: impl Iterator<Item = &'a Value>) -> Option<String> {
    let mut commands = std::collections::BTreeMap::new();
    let mut without = 0;
    let mut total = 0;
    let mut test = 0.;
    for p in parts {
        total += 1;
        let c = &p["header"]["cost"];
        if c.is_null() {
            without += 1;
            continue;
        }
        commands.insert(c["command"].as_str()?, c);
        for f in items(&p["testFiles"]) {
            test += number(&f["durationMs"]).unwrap_or_default();
        }
    }
    let n = commands.len();
    if n == 0 {
        return None;
    }
    let sum = |k: &str| commands.values().filter_map(|c| number(&c[k])).sum::<f64>();
    let hooks = sum("hooksMs");
    let threads = sum("threads") as i64;
    let sec = |ms: f64| format!("{} s", fixed(ms / 1000., if ms < 10000. { 2 } else { 1 }));
    let who = if threads == 1 {
        "1 process or thread".into()
    } else {
        format!("{threads} processes and threads")
    };
    let of = if n == 1 {
        String::new()
    } else {
        format!(" of {n} commands")
    };
    let share = if test > 0. {
        format!(
            "{}% of the test time ({})",
            fixed(100. * hooks / test, 1),
            sec(test)
        )
    } else {
        "no test time recorded".into()
    };
    let mut s = format!(
        "Squeal's recording took {} in {who}{of}, {share}; {} more after the command{}",
        sec(hooks),
        sec(sum("afterMs")),
        if n == 1 { "" } else { "s" }
    );
    if commands.values().any(|c| c.get("endpointsMs").is_some()) {
        s.push_str(&format!(
            "; {} hashing the checkout before and after {}",
            sec(sum("endpointsMs")),
            if n == 1 { "it" } else { "them" }
        ));
    }
    if without > 0 {
        s.push_str(&format!(
            "; {without} of {total} parts hold no cost (an older Squeal made them)"
        ));
    }
    Some(s)
}
pub(crate) fn saw_ci() -> bool {
    env::var("CI").is_ok_and(|s| !s.is_empty() && s != "false")
        || [
            "GITHUB_ACTIONS",
            "GITLAB_CI",
            "CIRCLECI",
            "BUILDKITE",
            "TF_BUILD",
            "JENKINS_URL",
            "TEAMCITY_VERSION",
            "BITBUCKET_COMMIT",
            "DRONE_BUILD_EVENT",
        ]
        .iter()
        .any(|name| env::var_os(name).is_some_and(|s| !s.is_empty()))
}
pub(crate) fn snapshot_fields(config: &Value) -> Value {
    use squeal_keys::environment::config_field_hash;
    let options = &config["snapshotOptions"];
    if let Some(o) = options.as_object() {
        Value::Object(
            o.iter()
                .filter(|(k, _)| *k != "updateSnapshot")
                .map(|(k, v)| (k.clone(), config_field_hash(v)))
                .collect(),
        )
    } else {
        object! {"(snapshotOptions)"=>config_field_hash(options)}
    }
}
pub(crate) fn vitest_resolves(root: &Path) -> bool {
    root.ancestors()
        .any(|p| p.join("node_modules/vitest/package.json").is_file())
}

#[test]
fn finds_dist_and_prefers_native_runner_host_beside_binaries() {
    let root = Temp::new().unwrap();
    let exe = root.0.join("bin/squeal");
    let dist = root.0.join("dist");
    fs::create_dir_all(dist.join("cli")).unwrap();
    let legacy = dist.join("cli/squeal.mjs");
    let native = dist.join("cli/runner-host.mjs");

    fs::write(&legacy, "").unwrap();
    assert_eq!(dist_for(&exe).as_ref(), Some(&dist));
    assert_eq!(host_cli(&dist), legacy);

    fs::write(&native, "").unwrap();
    assert_eq!(dist_for(&exe).as_ref(), Some(&dist));
    assert_eq!(host_cli(&dist), native);

    fs::remove_file(&legacy).unwrap();
    assert_eq!(dist_for(&exe).as_ref(), Some(&dist));
    assert_eq!(host_cli(&dist), native);
}

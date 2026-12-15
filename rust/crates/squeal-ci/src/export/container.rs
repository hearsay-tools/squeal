//! CI already runs on its target machine. Fingerprint installed packages
//! locally, without starting Docker or claiming an inspected image ID.
use super::*;
use squeal_exec::{Call, Node, Policy, output_text};
use squeal_json::array;
use squeal_keys::{
    digest::{sha256_hex, sha256_text},
    js::{compare_utf16, sort_utf16},
};
use std::{ffi::OsStr, time::Duration};
fn packages() -> Result<Value, String> {
    let command = concat!(
        "if command -v dpkg-query >/dev/null 2>&1; then echo dpkg; dpkg-query -W -f='${Package}=${Version}\\n'; ",
        "elif command -v apk >/dev/null 2>&1; then echo apk; apk info -vv 2>/dev/null; else echo none; fi"
    );
    let output = output_text(
        &Call::new("sh", &[OsStr::new("-c"), OsStr::new(command)]),
        &Policy {
            node: Node::ExecFileSync,
            timeout: Duration::from_secs(15),
            max_buffer: 64 << 20,
            read_stderr: true,
        },
    )
    .ok_or("this machine's packages could not be listed")?;
    let mut lines = output.lines().map(str::trim);
    let manager = lines.next().unwrap_or("none");
    let mut packages = lines.filter(|s| !s.is_empty()).collect::<Vec<_>>();
    sort_utf16(&mut packages);
    Ok(object! {"manager"=>manager,"hash"=>sha256_text(&packages.join("\n"))})
}
pub(super) fn descriptor(root: &Path, target: &Value) -> Result<Value, String> {
    let mut env = vec![];
    for (k, v) in entries(&target["env"]) {
        if matches!(
            k,
            "SQUEAL_SLOT"
                | "SQUEAL_WORKTREE_SLOT"
                | "TOX_PARALLEL_ENV"
                | "HOME"
                | "PYTHONPYCACHEPREFIX"
        ) {
            continue;
        }
        let var = if ["{slot}", "{slot0}", "{worktreeSlot}"]
            .iter()
            .any(|token| text(v).contains(token))
        {
            Some(text(v).to_owned())
        } else {
            std::env::var(k).ok()
        };
        if let Some(value) = var {
            env.push((k, value));
        }
    }
    env.sort_by(|a, b| compare_utf16(a.0, b.0));
    let env = env
        .into_iter()
        .map(|(k, v)| array![k, v])
        .collect::<Vec<_>>();
    let mut names = strings(&target["dependencyServices"]);
    sort_utf16(&mut names);
    if target["keyMode"] == "image-id" {
        let services = names
            .into_iter()
            .map(|s| array![s, "not-running"])
            .collect::<Vec<_>>();
        return Ok(
            object! {"keyMode"=>"image-id","imageId"=>"ci-uninspected","repoDigest"=>Value::Null,"env"=>env,"services"=>services},
        );
    }
    let services = names
        .into_iter()
        .map(|s| array![s, "not-running", array![]])
        .collect::<Vec<_>>();
    let mut inputs = strings(&target["dockerfileInputs"]);
    sort_utf16(&mut inputs);
    let inputs = inputs
        .into_iter()
        .map(|p| {
            let hash = root
                .join(&p)
                .canonicalize()
                .ok()
                .filter(|f| f.starts_with(root) && f.is_file())
                .and_then(|f| fs::read(f).ok())
                .map_or_else(|| "missing".into(), |bytes| sha256_hex(&[&bytes]));
            array![p, hash]
        })
        .collect::<Vec<_>>();
    Ok(
        object! {"keyMode"=>"build-content","packages"=>packages()?,"dockerfileInputs"=>inputs,"env"=>env,"services"=>services},
    )
}

//! Read candidate dates in a disposable, blob-free bare repository. Never
//! configure the checkout as a partial clone or persist its HTTP settings.
use super::{LOCAL, NETWORK, Refs, call, local};
use crate::parts::Temp;
use std::{collections::HashMap, env, fs, path::Path};

type Settings = Vec<(String, String)>;

pub(super) fn read(root: &Path, prefix: &str, refs: &Refs) -> Result<HashMap<String, i64>, String> {
    let scratch = Temp::new().map_err(|e| format!("cannot make a scratch repository: {e}"))?;
    let url = local(root, &["ls-remote", "--get-url", "origin"])
        .ok()
        .filter(|s| !s.is_empty())
        .ok_or("cannot read origin's URL")?;
    let format =
        local(root, &["rev-parse", "--show-object-format"]).unwrap_or_else(|_| "sha1".into());
    let repo = scratch.0.join("repo.git");
    local(
        &scratch.0,
        &[
            "init",
            "-q",
            "--bare",
            &format!("--object-format={format}"),
            "repo.git",
        ],
    )
    .map_err(|e| format!("cannot make a scratch repository: {e}"))?;
    let mut settings = config(root, &url);
    let trace = scratch.0.join("listing.trace");
    let fetch_trace = scratch.0.join("fetch.trace");
    let Some((first, _)) = refs.first_key_value() else {
        return Ok(HashMap::new());
    };
    settings.push((
        "GIT_TRACE_PACKET".into(),
        trace.to_string_lossy().into_owned(),
    ));
    run(
        &repo,
        &["ls-remote", "squeal", &format!("{prefix}/{first}")],
        true,
        &settings,
    )
    .map_err(|e| format!("cannot reach origin: {e}"))?;
    if !offers_filter(&trace) {
        return Err("origin offers no blob-free fetch".into());
    }
    settings.pop();
    settings.push((
        "GIT_TRACE_PACKET".into(),
        fetch_trace.to_string_lossy().into_owned(),
    ));
    let specs = refs
        .keys()
        .map(|id| format!("+{prefix}/{id}:refs/dated/{id}\n"))
        .collect::<String>();
    call(
        &repo,
        &[
            "fetch",
            "--quiet",
            "--no-tags",
            "--filter=blob:none",
            "--stdin",
            "squeal",
        ],
        NETWORK,
        true,
        Some(specs.as_bytes()),
        &settings,
    )
    .and_then(|a| a.success())
    .map_err(|e| format!("cannot fetch the results commits: {e}"))?;
    if !offers_filter(&fetch_trace) {
        return Err("origin stopped offering blob-free fetches during the fetch".into());
    }
    settings.pop();
    let listed = run(
        &repo,
        &[
            "for-each-ref",
            "--format=%(objectname) %(refname) %(committerdate:unix)",
            "refs/dated",
        ],
        false,
        &settings,
    )
    .map_err(|_| "cannot read the results commits")?;
    let mut dates = HashMap::new();
    for line in listed.lines() {
        let mut fields = line.split(' ');
        let (Some(oid), Some(name), Some(seconds)) = (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        if let Some(id) = name.strip_prefix("refs/dated/")
            && refs.get(id).is_some_and(|s| s == oid)
            && seconds.bytes().all(|b| b.is_ascii_digit())
            && let Some(ms) = seconds
                .parse::<i64>()
                .ok()
                .and_then(|s| s.checked_mul(1000))
        {
            dates.insert(id.to_owned(), ms);
        }
    }
    Ok(dates)
}

fn run(root: &Path, args: &[&str], network: bool, settings: &Settings) -> Result<String, String> {
    let answer = call(
        root,
        args,
        if network { NETWORK } else { LOCAL },
        network,
        None,
        settings,
    )?
    .success()?;
    Ok(String::from_utf8_lossy(&answer).into_owned())
}

fn config(root: &Path, url: &str) -> Settings {
    let local_path =
        !url.starts_with('/') && !url.split('/').next().is_some_and(|s| s.contains(':'));
    let url = if local_path {
        root.join(url).to_string_lossy().into_owned()
    } else {
        url.to_owned()
    };
    let mut entries = vec![("remote.squeal.url".to_owned(), url)];
    if let Ok(local) = local(
        root,
        &[
            "config",
            "--local",
            "--includes",
            "--null",
            "--get-regexp",
            r"^(http|credential)\.",
        ],
    ) {
        for entry in local.split('\0') {
            if let Some((key, value)) = entry.split_once('\n')
                && !key.is_empty()
            {
                entries.push((key.into(), value.into()));
            }
        }
    }
    // As in the original checkout, process settings follow repository ones.
    let count = env::var("GIT_CONFIG_COUNT")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or_default();
    for i in 0..count {
        entries.push((
            env::var(format!("GIT_CONFIG_KEY_{i}")).unwrap_or_default(),
            env::var(format!("GIT_CONFIG_VALUE_{i}")).unwrap_or_default(),
        ));
    }
    let mut settings = vec![
        ("GIT_NO_LAZY_FETCH".into(), "1".into()),
        ("GIT_CONFIG_COUNT".into(), entries.len().to_string()),
    ];
    for (i, (key, value)) in entries.into_iter().enumerate() {
        settings.push((format!("GIT_CONFIG_KEY_{i}"), key));
        settings.push((format!("GIT_CONFIG_VALUE_{i}"), value));
    }
    settings
}

fn offers_filter(path: &Path) -> bool {
    let Ok(data) = fs::read_to_string(path) else {
        return false;
    };
    data.lines()
        .find_map(|line| {
            let (_, packet) = line.split_once("packet:")?;
            let (who, caps) = packet.trim_start().split_once("< fetch=")?;
            (!who.contains(char::is_whitespace)).then_some(caps)
        })
        .is_some_and(|caps| caps.split(' ').any(|cap| cap == "filter"))
}

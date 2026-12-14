//! Read-only edit impact (spec 015 D11). Load the two snapshots before probing
//! source files or simulating counterfactual edits.
mod args;
mod called;
mod coverage;
mod cuts;
mod declared;
mod facts;
mod format;
pub use format::format_report;
mod model;
mod paths;
mod rank;
mod read;
mod record;
mod report;
mod walks;

pub use args::{Options, USAGE};
use squeal_json::{Value, object};
use squeal_policy::{facts::PolicyFacts, load_policy};
use squeal_status::open;
use squeal_store::{
    StoreKind,
    layout::{self, StorePaths},
};
use std::path::Path;

/// Returns the v3 report, an unavailable answer (`available: false`), or a usage error.
pub fn report(cwd: &Path, options: &Options, command: &str) -> Result<Value, String> {
    let outside = || Value::from(open::outside(cwd).to_object());
    // Resolve only the directory we stand in. Named and cut targets can be absent.
    let real = cwd.canonicalize().ok();
    let cwd = real.as_deref().unwrap_or(cwd);
    let Some(root) = layout::find_worktree_root(cwd) else {
        return Ok(outside());
    };
    let loaded = load_policy(&root);
    let policy =
        PolicyFacts::of(&root, &loaded).map_err(|why| why.to_string_lossy().into_owned())?;
    let spec = options.resolve(&root, cwd, &policy)?;
    let Some(common) = layout::resolve_common_dir(&root).ok().flatten() else {
        return Ok(outside());
    };
    let paths = StorePaths::of(&common);
    let result = squeal_store::read(&paths.store, StoreKind::Main, |db| {
        let mut named = vec![];
        for path in &options.paths {
            let Some(name) = args::relative(&root, cwd, path) else {
                let message = format!("\"{path}\" is outside the worktree {}", root.display());
                return Ok(Err(
                    object! {"v" => 1, "available" => false, "message" => message},
                ));
            };
            named.push(name);
        }
        let id = layout::worktree_id_for(&root).map_err(|e| squeal_store::StoreError::Decode {
            store: paths.store.clone(),
            column: "worktree_id".into(),
            reason: e.to_string(),
        })?;
        let data = read::snapshot(db, &paths.code, &id, &loaded, &policy, &spec)?;
        Ok(Ok((data, named, id)))
    });
    match result {
        // Node throws an Error for truncated deflate, not the store codec's TypeError.
        Err(squeal_store::StoreError::Decode { column, reason, .. })
            if column == "imports" && reason == walks::UNEXPECTED_EOF =>
        {
            Ok(open::Unavailable {
                reason: "store-unreadable",
                message: format!("status unavailable, store unreadable: Error: {reason}").into(),
            }
            .to_object()
            .into())
        }
        Err(e) => Ok(open::unavailable_of(&e, &paths).to_object().into()),
        Ok(Err(answer)) => Ok(answer),
        Ok(Ok(((mut data, requests), named, id))) => {
            requests.apply(&paths.code, &id, &mut data);
            data.prepare(&root);
            Ok(report::build(&data, options, &named, &spec, command))
        }
    }
}

fn items(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}
fn share(part: f64, total: f64) -> f64 {
    if total == 0. { 0. } else { part / total }
}
fn number(value: &Value) -> f64 {
    match value {
        Value::Real(x) => *x,
        Value::Int(n) => *n as f64,
        _ => 0.,
    }
}
fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

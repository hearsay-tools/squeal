use super::{
    session::{mib, size},
    *,
};
use crate::{
    settings::number,
    tree::{WRITE_BYTES, tree_paths_for, writes_for},
    tree_install::LOCKFILES,
    tree_wire::{HOST_PROVIDER, TreeWrite},
};
use squeal_json::{Object, object};
use squeal_wire::{Method, Notice};

pub(super) fn without(v: &Value, keys: &[&str]) -> Result<Object> {
    Ok(v.as_object()
        .ok_or("runner host: expected object")?
        .iter()
        .filter(|(k, _)| !k.as_str().is_some_and(|s| keys.contains(&s)))
        .map(|(k, v)| (k, v.clone()))
        .collect())
}
/// Do not send local temp, cache or provider paths, even when only one
/// runner in the project has enabled remote coverage.
pub fn remote_adapter_options(options: &Value, tree: &str, coverage: Coverage) -> Result<Value> {
    let mapped = coverage == Coverage::Remote;
    let mut out = without(options, if mapped { &[] } else { &["coverage"] })?;
    if mapped && options.get("coverage").is_some() {
        out.insert(
            "coverage",
            object! {"provider"=>HOST_PROVIDER,"tempDir"=>format!("{tree}/tmp/coverage")},
        );
    }
    if let Some(data) = options.get("process") {
        let mut process = without(
            data,
            if mapped {
                &["tempDir", "cacheDir"]
            } else {
                &["tempDir", "cacheDir", "coverage"]
            },
        )?;
        process.insert("tempDir", format!("{tree}/tmp"));
        if let Some(cache) = data["cacheDir"].as_js_str() {
            let mut units: Vec<_> = cache.units().collect();
            while units.last() == Some(&47) {
                units.pop();
            }
            let name = units.rsplit(|&c| c == 47).next().unwrap();
            let mut path = JsString::from(format!("{tree}/cache/"));
            path.push_js(&JsString::from_utf16(name.to_vec()));
            process.insert("cacheDir", path);
        }
        out.insert("process", process);
    }
    Ok(out.into())
}
pub(super) fn remote_policy(policy: Value, coverage: Coverage) -> Result<Value> {
    let Value::Object(mut policy) = policy else {
        return Err("expected host policy".into());
    };
    if coverage == Coverage::Off {
        policy.insert("coverage", false);
        policy.insert("coverageChildren", false);
    }
    Ok(policy.into())
}

names!(PoolTierKind { Backlog=>"backlog", Checkpoint=>"checkpoint" });
#[derive(Default, Debug)]
pub struct AdmitAsk {
    pub want: f64,
    pub least: f64,
    pub token: Option<JsString>,
    pub kind: Option<PoolTierKind>,
}
#[derive(Debug, PartialEq)]
pub struct AdmitAnswer {
    pub grant: f64,
    pub refusal: Option<JsString>,
    pub failed: Option<JsString>,
}
impl RemoteHost {
    pub fn admit(&self, ask: &AdmitAsk) -> Result<AdmitAnswer> {
        let mut o = Object::new();
        o.insert("want", ask.want);
        o.insert("least", ask.least);
        if let Some(t) = &ask.token {
            o.insert("token", t)
        }
        if let Some(k) = ask.kind {
            o.insert("kind", k.as_str())
        }
        let answer = self.channel.call(Method::Admit, vec![o.into()])?;
        let text = |key| {
            answer
                .get(key)
                .map(|v| v.as_js_str().cloned().ok_or("invalid admission text"))
                .transpose()
        };
        Ok(AdmitAnswer {
            grant: number(&answer["grant"]).ok_or("expected admission grant")?,
            refusal: text("refusal")?,
            failed: text("failed")?,
        })
    }
    pub fn blobs(&self, paths: &[JsString]) -> Result<Object> {
        let Value::Object(blobs) = self.channel.call(Method::Blobs, vec![paths.into()])? else {
            return Err("expected host blobs".into());
        };
        Ok(blobs)
    }
    /// A caller publishes a changed policy before submitting the next call.
    pub fn update_policy(&mut self, policy: Value) -> Result<()> {
        self.publish_policy(policy)
    }
    pub(crate) fn publish_policy(&self, policy: Value) -> Result<()> {
        let policy = remote_policy(policy, self.coverage)?;
        let mut current = self.policy.lock().unwrap();
        if policy != *current {
            self.channel.notice(Notice::Policy(policy.clone()))?;
            *current = policy;
        }
        Ok(())
    }
    /// Questions that need no answer of one another, sent together: over a slow
    /// connection each round trip counts (032-1032).
    pub(crate) fn call_together<const N: usize>(&self, methods: [Method; N]) -> Result<[Value; N]> {
        let ms = self.channel.deadlines.call_ms;
        let mut calls = Vec::with_capacity(N);
        for method in methods {
            calls.push(self.channel.submit(method, vec![], ms, false)?);
        }
        let mut answers = [const { Value::Null }; N];
        for (answer, call) in answers.iter_mut().zip(calls) {
            *answer = call.wait()?;
        }
        Ok(answers)
    }
    /// Unmodified adapter calls preserve extension fields, including UTF-16 paths.
    pub fn call(&self, method: Method, args: Vec<Value>) -> Result<Value> {
        match method {
            Method::TestFiles
            | Method::Affected
            | Method::Closure
            | Method::Environment
            | Method::Enumerate
            | Method::Recheck
            | Method::GlobalSetups => self.channel.call(method, args),
            _ => Err("use the corresponding remote session method".into()),
        }
    }
    pub fn invalidate(&self, paths: &[Value]) -> Result<Value> {
        let changed = paths
            .iter()
            .filter(|v| v["kind"].as_str() != Some("touch"))
            .map(|v| {
                v["path"]
                    .as_js_str()
                    .cloned()
                    .ok_or("expected invalidated path")
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let env = &self.launch.env;
        let writes = writes_for(
            env.root(),
            &changed,
            &tree_paths_for(env, &changed)?,
            WRITE_BYTES,
        );
        self.launch.line(invalidate_line(paths, &writes));
        let lockfile = changed.iter().any(|p| {
            p.as_str().is_some_and(|s| {
                LOCKFILES.contains(&s.trim_end_matches('/').rsplit('/').next().unwrap())
            })
        });
        let mut args = vec![paths.into()];
        if writes.len() == 1 && !lockfile {
            args.push(writes[0].json());
        } else {
            for write in writes {
                self.channel.call(Method::Write, vec![write.json()])?;
            }
            if lockfile {
                self.install()?;
            }
        }
        self.channel.call(Method::Invalidate, args)
    }
}

pub fn invalidate_line(paths: &[Value], writes: &[TreeWrite]) -> JsString {
    let s = |n| if n == 1 { "" } else { "s" };
    let mut line = JsString::from(format!(
        "invalidate of {} path{} (",
        paths.len(),
        s(paths.len())
    ));
    for (i, p) in paths.iter().take(10).enumerate() {
        if i != 0 {
            line.push_str(", ");
        }
        line.push_str(p["kind"].as_str().unwrap_or("undefined"));
        line.push_str(" ");
        if let Some(path) = p["path"].as_js_str() {
            line.push_js(path);
        }
    }
    if paths.len() > 10 {
        line.push_str(&format!(", {} more", paths.len() - 10));
    }
    let files: usize = writes.iter().map(|w| w.files.len()).sum();
    line.push_str(&format!(
        "), {files} file{} written ({})",
        s(files),
        mib(size(writes))
    ));
    line
}

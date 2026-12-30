//! ESLint provider over Node `lint-worker.mjs` bridge (`src/core/lint/provider/`).
mod configs;
pub use configs::CONFIG_NAMES;
mod protocol;
mod socket;
mod thread;
use self::thread::{Failure, Thread};
use super::*;
use crate::pass::source;
use squeal_json::{Value, object};
use std::{
    ffi::OsString,
    path::PathBuf,
    time::{Duration, Instant},
};

/// The meaning of the observations in each key, pinned to protocol.ts.
pub const PROVIDER_VERSION: i64 = 6;

/// Worktree-specific executable, worker bundle, environment and per-step budgets.
pub struct EslintOptions {
    pub root: PathBuf,
    pub live_pid: LivePid,
    pub node: PathBuf,
    pub env: BTreeMap<OsString, OsString>,
    pub script: PathBuf,
    pub guard_ms: u64,
    pub start_ms: u64,
}
impl EslintOptions {
    pub fn new(
        root: impl Into<PathBuf>,
        node: impl Into<PathBuf>,
        env: BTreeMap<OsString, OsString>,
        script: impl Into<PathBuf>,
    ) -> Self {
        Self {
            root: root.into(),
            live_pid: LivePid::default(),
            node: node.into(),
            env,
            script: script.into(),
            guard_ms: 5000,
            start_ms: 60000,
        }
    }
}

/// One serialized worker per root. Only thread failures consume the restart budget.
pub struct EslintProvider {
    options: EslintOptions,
    format: ObjectFormat,
    thread: Option<Thread>,
    configs: configs::Configs,
    declaration: Option<LintDeclaration>,
    env: LintEnvironment,
    off: Option<String>,
    failures: Vec<Instant>,
}
fn invalid() -> Failure {
    Failure::Thread("invalid ESLint worker answer".into())
}
fn unavailable(e: Failure) -> LintOff {
    LintOff { off: e.reason() }
}
impl EslintProvider {
    pub fn new(options: EslintOptions) -> Self {
        Self {
            options,
            format: ObjectFormat::Sha1,
            thread: None,
            configs: Default::default(),
            declaration: None,
            env: Default::default(),
            off: None,
            failures: vec![],
        }
    }
    fn check(&mut self, paths: &[&str]) -> Result<(), LintOff> {
        self.verify_configs(paths).inspect_err(|_| self.close())
    }
    fn pin(&mut self) -> Result<(), LintOff> {
        self.configs
            .pin(&self.options.root, self.format)
            .inspect_err(|_| self.close())
    }
    fn load(&mut self, level: Option<LintRefresh>) -> Result<(), LintOff> {
        // Even the initial open takes a snapshot, which can run configOf for
        // tsconfig files before the first explicit inputs request.
        if level != Some(LintRefresh::None) || self.thread.is_none() && self.configs.standalone() {
            self.pin()?;
        } else {
            self.check(&[])?;
        }
        self.start(level.map(|l| l == LintRefresh::Instance))
            .map_err(unavailable)
    }
    fn third_failure(&mut self, now: Instant) -> bool {
        self.failures
            .retain(|t| now.duration_since(*t) < Duration::from_secs(600));
        self.failures.push(now);
        self.failures.len() >= 3
    }
    fn failed(&mut self, e: Failure) -> Failure {
        if matches!(e, Failure::Call(_)) {
            return e;
        }
        self.close();
        match e {
            Failure::Off(reason) => self.off = Some(reason),
            Failure::Thread(ref reason) => {
                if !self.third_failure(Instant::now()) {
                    return e;
                }
                self.off = Some(format!("the ESLint worker failed 3 times; {reason}"));
            }
            _ => return e,
        }
        Failure::Off(self.off.clone().unwrap())
    }
    fn call(&mut self, msg: Value, load: bool) -> Result<Value, Failure> {
        let start = self.options.start_ms;
        let guard = if load { start } else { self.options.guard_ms };
        self.thread.as_mut().unwrap().call(msg, guard, start)
    }
    fn snapshot(&mut self, fresh: bool) -> Result<bool, Failure> {
        let answer = self.call(object! {"type"=>"refresh","fresh"=>fresh}, true)?;
        if answer["type"] != "snapshot" {
            return Err(invalid());
        }
        // Only an existing thread can have kept an old program resolution.
        if self.declaration.is_some() && answer["moved"].as_bool() == Some(true) {
            return Ok(false);
        }
        self.declaration = Some(protocol::declaration(&answer).ok_or_else(invalid)?);
        protocol::answered(&mut self.env, &answer).ok_or_else(invalid)?;
        Ok(true)
    }
    fn spawn(&mut self) -> Result<bool, Failure> {
        if !self.options.script.is_file() {
            return Err(Failure::Off(
                "the ESLint worker's script is not built".into(),
            ));
        }
        self.env = Default::default();
        self.thread = Some(Thread::spawn(&self.options, self.format)?);
        let answer = self.call(object! {"type"=>"open"}, true)?;
        if answer["type"] != "open" {
            return Err(invalid());
        }
        self.snapshot(false)
    }
    /// A new thread has already loaded a fresh instance. Retry crashes, never a hung load.
    fn start(&mut self, refresh: Option<bool>) -> Result<(), Failure> {
        loop {
            if let Some(reason) = &self.off {
                return Err(Failure::Off(reason.clone()));
            }
            let fresh = self.declaration.is_none() || refresh == Some(true);
            let answer = if let Some(thread) = &self.thread {
                match thread.idle() {
                    Err(e) => Err(e),
                    Ok(()) if self.declaration.is_none() => self.snapshot(false),
                    Ok(()) => match refresh {
                        Some(reload) => self.snapshot(reload),
                        None => return Ok(()),
                    },
                }
            } else {
                self.spawn()
            };
            // A moved snapshot is discarded. Its replacement, even on an
            // inputs/lint retry, must prove the original pins before use.
            let env = match &answer {
                Ok(false) => {
                    self.close();
                    continue;
                }
                Ok(true) => Some(&self.env),
                Err(_) => None,
            };
            self.configs
                .verify_snapshot(&self.options.root, self.format, fresh, env)
                .inspect_err(|_| self.close())
                .map_err(|e| Failure::Off(e.off))?;
            if let Err(e) = answer {
                match self.failed(e) {
                    Failure::Thread(_) => continue,
                    other => return Err(other),
                }
            }
            return Ok(());
        }
    }
    fn ask(&mut self, msg: Value) -> Result<Value, Failure> {
        self.start(None)?;
        self.call(msg, false).map_err(|e| self.failed(e))
    }
}
impl LintProvider for EslintProvider {
    fn prepare_configs(&mut self, files: &[(String, String)]) -> bool {
        self.configs.prepare(files)
    }
    fn open(&mut self, format: ObjectFormat) -> Result<LintDeclaration, LintOff> {
        self.close();
        self.format = format;
        self.off = None;
        self.failures.clear();
        self.load(None)?;
        Ok(self.declaration.clone().unwrap())
    }
    fn refresh(&mut self, level: LintRefresh) -> Result<LintSnapshot, LintOff> {
        if level != LintRefresh::None {
            self.off = None;
            self.failures.clear();
        }
        if level == LintRefresh::Thread {
            self.close();
        }
        self.load(Some(level))?;
        Ok(LintSnapshot {
            declaration: self.declaration.clone().unwrap(),
            environment: self.env.clone(),
        })
    }
    fn inputs(&mut self, paths: &[String]) -> Result<BTreeMap<String, LintFileInputs>, String> {
        let names: Vec<_> = paths.iter().map(String::as_str).collect();
        self.check(&names).map_err(|e| e.off)?;
        let mut ask = || {
            let answer = self.ask(object! {"type"=>"inputs","paths"=>paths});
            self.check(&names).map_err(|e| e.off)?;
            Ok::<_, String>(answer)
        };
        let answer = match ask()? {
            Err(Failure::Timeout(_)) => ask()?,
            other => other,
        }
        .map_err(Failure::reason)?;
        protocol::inputs(&answer).ok_or_else(|| self.failed(invalid()).reason())
    }
    fn verify_configs(&self, paths: &[&str]) -> Result<(), LintOff> {
        self.configs.verify(&self.options.root, self.format, paths)
    }
    fn lint(&mut self, files: &[LintFile]) -> Result<LintRunReport, LintOff> {
        let names: Vec<_> = files.iter().map(|f| f.path.as_str()).collect();
        // A standalone lint can respawn after timeout without a revision.
        // A pass must keep the original pins even across worker retries.
        if self.thread.is_none() && self.configs.standalone() {
            self.pin()?;
        }
        self.check(&names)?;
        let answer = self.ask(
            object! {"type"=>"lint","files"=>files.iter().map(protocol::file).collect::<Vec<_>>()},
        );
        self.check(&names)?;
        let results = match answer.and_then(|a| {
            let decoded = protocol::results(&a, files);
            protocol::answered(&mut self.env, &a)
                .and(decoded)
                .ok_or_else(|| self.failed(invalid()))
        }) {
            Ok(results) => results,
            Err(Failure::Off(off)) => return Err(LintOff { off }),
            Err(e) => {
                let timed_out = matches!(e, Failure::Timeout(_));
                let unknown = e.reason();
                files
                    .iter()
                    .map(|f| {
                        (
                            f.path.clone(),
                            LintFileResult::Unknown {
                                unknown: unknown.clone(),
                                timed_out,
                            },
                        )
                    })
                    .collect()
            }
        };
        Ok(LintRunReport {
            environment: self.env.clone(),
            results,
        })
    }
    fn close(&mut self) {
        self.thread = None;
        self.declaration = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failures_drop_out_at_exactly_ten_minutes() {
        let options = EslintOptions::new(".", "node", BTreeMap::new(), "worker.js");
        let mut provider = EslintProvider::new(options);
        let first = Instant::now();
        let later = first + Duration::from_secs(600);
        assert!(!provider.third_failure(first));
        assert!(!provider.third_failure(first + Duration::from_secs(1)));
        assert!(!provider.third_failure(later));
        assert!(provider.third_failure(later));
    }
}

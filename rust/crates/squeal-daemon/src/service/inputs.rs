//! Validate settings before disrupting an old owner and again after waiting.
use super::{Service, temp};
use crate::socket::{Refusal, Reply, Settings};
use rustix::fs::{Access, access};
use squeal_engine::keying::ci_mode;
use squeal_hooks::{Action, Hook, stop};
use squeal_json::object;
use std::{
    ffi::OsStr,
    io,
    time::{Duration, Instant},
};

impl Service {
    // A hook observing a pinned engine does not submit a new validation
    // environment. Use the registration's inputs for the whole operation,
    // including the lifecycle seed and the rechecks under exclusion. Never
    // send the engine environment back to the caller or modify it on join.
    // Without an engine (`squeal stop`) the same holds for the root's History:
    // the first session of any terminal minted it (032-986).
    pub(super) fn hook_inputs(
        &self,
        mut caller: Settings,
        engine: Option<&str>,
        end: Instant,
    ) -> Result<Settings, Refusal> {
        let (active, history);
        let owner = if let Some(id) = engine {
            active = self
                .registry
                .lock()
                .unwrap()
                .active(&caller.root, id, end)?;
            &active.settings
        } else {
            history = self.registry.lock().unwrap().inactive(&caller.root);
            let Some(history) = &history else {
                return Ok(caller);
            };
            &history.settings
        };
        match differing(&mut caller, owner)? {
            None => Ok(caller),
            Some(_) => Err(Refusal::Conflict),
        }
    }

    /// Why `hook_inputs` refuses this caller, for as long as the root keeps
    /// its engine or History. Null: it does not.
    pub(super) fn differs(&self, mut caller: Settings) -> Reply {
        let owner = self.registry.lock().unwrap().settings(&caller.root);
        let name = match owner {
            Some(owner) => differing(&mut caller, &owner)?,
            None => None,
        };
        Ok(object! {"differs"=>name})
    }

    pub(super) fn validate(&self, s: &Settings) -> Result<(), Refusal> {
        self.scratch
            .validate_root(&s.root)
            .map_err(|_| Refusal::Invalid)?;
        if !temp::separate(&s.root, &self.temp) {
            return Err(Refusal::Invalid);
        }
        s.validate_runtime()?;
        s.worktree_env(&self.temp).map_err(|_| Refusal::Invalid)?;
        Ok(())
    }
}

/// The first input of the results that the caller has otherwise than `owner`,
/// by its name. Without one the caller gets the owner's environment.
fn differing(caller: &mut Settings, owner: &Settings) -> Result<Option<String>, Refusal> {
    if caller == owner {
        return Ok(None);
    }
    // Preserve the literal runtime and registration fences. Only ambient
    // variables that are not part of result identity may differ. Do not
    // hold the registry lock across the bounded policy read.
    if ci_mode(&caller.env) != ci_mode(&owner.env) {
        return Ok(Some("CI".into()));
    }
    caller.validate_runtime()?;
    let policy =
        squeal_policy::load_bounded_policy(&owner.root).map_err(|_| Refusal::Unavailable)?;
    if policy.unparsed || policy.retained().contains(&"env") {
        return Err(Refusal::Unavailable);
    }
    let policy = squeal_json::Value::Object(policy.policy);
    for name in policy["env"]["allowlist"]
        .as_array()
        .ok_or(Refusal::Invalid)?
    {
        let name = name.as_str().ok_or(Refusal::Invalid)?;
        let key = OsStr::new(name);
        if caller.env.get(key) != owner.env.get(key) {
            return Ok(Some(name.into()));
        }
    }
    caller.env.clone_from(&owner.env);
    if caller == owner {
        return Ok(None);
    }
    // The literal spelling counts, as in `Settings::eq`.
    let name = [
        ("HOME", &caller.home, &owner.home),
        ("git", &caller.git, &owner.git),
        ("node", &caller.node, &owner.node),
    ]
    .into_iter()
    .find(|(_, a, b)| a.as_os_str() != b.as_os_str())
    .map_or("SQUEAL_RUNNER_HOST", |(name, ..)| name);
    Ok(Some(name.into()))
}

impl Settings {
    // History and private admissions may not have an engine environment yet.
    pub(super) fn validate_literals(&self) -> Result<(), Refusal> {
        self.check_size().map_err(|_| Refusal::TooLarge)?;
        if [&self.root, &self.home, &self.bundle, &self.git]
            .into_iter()
            .map(|p| p.as_path())
            .chain(self.session_node())
            .any(|path| !path.is_absolute())
            || self
                .env
                .iter()
                .any(|(k, v)| k.is_empty() || k.to_str().is_none() || v.to_str().is_none())
        {
            return Err(Refusal::Invalid);
        }
        Ok(())
    }

    pub(super) fn validate_runtime(&self) -> Result<(), Refusal> {
        if !self.env.contains_key(OsStr::new("PATH")) {
            return Err(Refusal::Invalid);
        }
        self.validate_tools()
    }

    pub(super) fn validate_tools(&self) -> Result<(), Refusal> {
        if !self.bundle.is_absolute()
            || !self.git.is_file()
            || access(&self.git, Access::EXEC_OK).is_err()
            || self.session_node().is_some_and(|node| {
                !node.is_file()
                    || access(node, Access::EXEC_OK).is_err()
                    || !self.bundle.is_file()
                    || access(&self.bundle, Access::READ_OK).is_err()
            })
        {
            return Err(Refusal::Invalid);
        }
        Ok(())
    }
}

impl crate::hook_presence::Git<'_> {
    /// Probe only after releasing ownership. A timeout is a completed probe
    /// with no clean HEAD. Never retry it or hide a failed cleanup.
    pub(super) fn probe_head(&self, by: Instant) -> io::Result<Option<String>> {
        match self.clean_head(by) {
            Err(e) if e.kind() == io::ErrorKind::TimedOut => Ok(None),
            result => result,
        }
    }
}

/// Implement only on trusted, unfinished local state. Count all variable storage
/// (allocated capacities) besides the machine's asked names, with checked sums.
/// No receipt, reservation, engine, lease or client-supplied progress.
pub(super) trait Progress {
    fn retained(&self) -> Result<Retained<'_>, Refusal>;
}

pub(super) struct Retained<'a> {
    pub slow: Option<&'a stop::Slow>,
    pub other_bytes: usize,
}

pub(super) struct WaitInputs {
    settings: Settings,
    pub original: Hook,
}

impl WaitInputs {
    // Bound the retained literal fields together before copying. The native codec
    // separately bounds escaping, framing and envelope bytes on the actual wire.
    pub(super) fn new(s: &Settings, hook: &Hook, expiry: Instant) -> Result<Self, Refusal> {
        if !matches!(hook.action, Action::Prepare(_))
            || expiry > Instant::now() + Duration::from_secs(3600)
        {
            return Err(Refusal::Invalid);
        }
        const MAX_INPUT_BYTES: usize = 256 * 1024;
        s.check_size().map_err(|_| Refusal::TooLarge)?;
        let payload = hook.encode()?;
        let paths = [&s.root, &s.home, &s.git, &s.node, &s.bundle];
        let mut sizes = paths
            .iter()
            .map(|p| p.as_os_str().len())
            .chain(s.env.iter().flat_map(|(k, v)| [k.len(), v.len()]))
            .chain([squeal_json::to_string(&payload).len()]);
        sizes
            .try_fold(MAX_INPUT_BYTES, usize::checked_sub)
            .ok_or(Refusal::TooLarge)?;
        Ok(Self {
            settings: s.clone(),
            original: hook.clone(),
        })
    }

    pub(super) fn matches(&self, settings: &Settings, hook: &Hook) -> bool {
        self.original.harness == hook.harness
            && self.original.session == hook.session
            && self.original.agent == hook.agent
            && &self.settings == settings
    }
}

impl Retained<'_> {
    pub(super) fn check(self) -> Result<(), Refusal> {
        let left = stop::MAX_ASKED_BYTES
            .checked_sub(self.other_bytes)
            .ok_or(Refusal::TooLarge)?;
        if self
            .slow
            .is_some_and(|slow| !slow.fits(stop::MAX_ASKED_NAMES, left))
        {
            return Err(Refusal::TooLarge);
        }
        Ok(())
    }
}

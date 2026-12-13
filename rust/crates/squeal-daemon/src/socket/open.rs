//! Tag 11 compares the first observation. Null engine requires actual absence.
use super::{Request, Settings, invalid, native};
use crate::{
    consumers::{Absence, Key},
    lifecycle::{OpenPrior, OpenTarget},
};
use squeal_hooks::{Generation, Harness, Hook, Lifecycle};
use squeal_json::{Value, array};
use squeal_store::layout::worktree_id_of_real_path;
use std::io;

pub struct OpenCheck {
    engine: Option<String>,
    history: Option<String>,
    pub prior: OpenPrior,
}

fn key<T>(settings: &Settings, hook: &Hook<T>) -> io::Result<Key> {
    Key::new(
        &worktree_id_of_real_path(settings.root.to_str().ok_or_else(invalid)?),
        hook.session.as_str().ok_or_else(invalid)?,
        hook.agent.as_str().ok_or_else(invalid)?,
    )
    .map_err(|_| invalid())
}

impl OpenPrior {
    /// First observation on an initialized Main. Never repeat after Preflight.
    pub fn observe<T>(
        scratch: &super::Scratch,
        settings: &Settings,
        hook: &Hook<T>,
    ) -> io::Result<Self> {
        scratch.validate_root(&settings.root)?;
        let key = key(settings, hook)?;
        crate::writer::snapshot(scratch, squeal_store::StoreKind::Main, |tx| {
            Self::capture(tx, &key, key.resolve(tx)?.as_ref(), hook.harness)
        })
    }
}

impl OpenCheck {
    pub fn new(target: OpenTarget<'_>, prior: OpenPrior) -> Box<Self> {
        let (engine, history) = match target {
            OpenTarget::Engine(id) => (Some(id.into()), None),
            OpenTarget::Inactive { history } => (None, history.map(str::to_owned)),
        };
        Box::new(Self {
            engine,
            history,
            prior,
        })
    }

    pub fn target(&self) -> OpenTarget<'_> {
        match &self.engine {
            Some(id) => OpenTarget::Engine(id),
            None => OpenTarget::Inactive {
                history: self.history.as_deref(),
            },
        }
    }

    pub(super) fn encode(&self, settings: &Settings, hook: &Hook<Lifecycle>) -> io::Result<Value> {
        let payload = hook.encode().map_err(|_| invalid())?;
        let prior = match &self.prior {
            OpenPrior::Present(stamp) => stamp.value(),
            OpenPrior::Absent(harness, absence) => {
                let (original, last) = absence.wire();
                // The wire carries one identity. Never re-key an earlier absence.
                if hook.harness != *harness || *original != key(settings, hook)? {
                    return Err(invalid());
                }
                array!["absent", last.map(|g| &g.0)]
            }
        };
        Ok(array![
            self.engine.as_ref(),
            self.history.as_ref(),
            prior,
            payload
        ])
    }

    pub(super) fn decode(settings: Settings, last: &Value) -> io::Result<Request> {
        let Some([engine, history, prior, payload]) = last.as_array().map(Vec::as_slice) else {
            return Err(invalid());
        };
        let hook = Hook::decode_lifecycle(payload).map_err(|_| invalid())?;
        if !matches!(hook.action, Lifecycle::Open { .. })
            || !matches!(
                hook.harness,
                Harness::ClaudeCode | Harness::Codex | Harness::Antigravity
            )
        {
            return Err(invalid());
        }
        let target = match (engine, history) {
            (Value::Null, Value::Null) => OpenTarget::Inactive { history: None },
            (Value::Null, h) => OpenTarget::Inactive {
                history: Some(
                    h.as_str()
                        .filter(|s| native::history(s))
                        .ok_or_else(invalid)?,
                ),
            },
            (e, Value::Null) => {
                OpenTarget::Engine(e.as_str().filter(|s| native::hex(s)).ok_or_else(invalid)?)
            }
            _ => return Err(invalid()),
        };
        let prior = match prior.as_array().map(Vec::as_slice) {
            Some([tag, last]) if *tag == "absent" => {
                let fence = match last {
                    Value::Null => None,
                    v => Some(Generation(
                        v.as_str()
                            .filter(|s| s.strip_prefix('g').is_some_and(native::hex))
                            .ok_or_else(invalid)?
                            .into(),
                    )),
                };
                OpenPrior::Absent(
                    hook.harness,
                    Absence::from_wire(key(&settings, &hook)?, fence),
                )
            }
            _ => OpenPrior::Present(
                native::Stamp::read(prior)
                    .filter(|s| s.leave.is_none())
                    .ok_or_else(invalid)?,
            ),
        };
        Ok(Request::HookOpen {
            settings,
            hook,
            check: Self::new(target, prior),
        })
    }
}

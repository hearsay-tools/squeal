//! Register and native operations share six literal fields. Only the last slot differs.
use super::super::OpenCheck;
use super::{
    BIND, INTEND, REGISTER, Request, Value, args, invalid, js, path, registration, text, transport,
    utf8,
};
use crate::socket::{Settings, native};
use squeal_json::array;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io;
use std::path::Path;

const MAX_ENV: usize = 2048;

impl Settings {
    // Keep literal session paths for equality and existing callers. Only an
    // explicitly empty Node slot means absent, never a failed tool probe.
    pub(crate) fn session_node(&self) -> Option<&Path> {
        (!self.node.as_os_str().is_empty()).then_some(&self.node)
    }

    // Check before copying the caller's inputs. The encoded frame has a separate cap.
    pub(crate) fn check_size(&self) -> io::Result<()> {
        for path in [&self.root, &self.home, &self.git, &self.node, &self.bundle] {
            utf8(path)?;
        }
        if self.env.len() > MAX_ENV
            || self
                .env
                .iter()
                .map(|(k, v)| k.len() + v.len())
                .sum::<usize>()
                > transport::MAX_REQUEST
        {
            return Err(invalid());
        }
        Ok(())
    }

    pub(crate) fn params(&self, last: Value) -> io::Result<Value> {
        self.check_size()?;
        let env = self
            .env
            .iter()
            .map(|(k, v)| {
                Ok(array![
                    k.to_str().ok_or_else(invalid)?,
                    v.to_str().ok_or_else(invalid)?
                ])
            })
            .collect::<io::Result<Vec<_>>>()?;
        Ok(array![
            utf8(&self.root)?,
            utf8(&self.home)?,
            utf8(&self.git)?,
            self.session_node().map(utf8).transpose()?,
            utf8(&self.bundle)?,
            env,
            last
        ])
    }
}

fn env(v: &Value) -> io::Result<BTreeMap<OsString, OsString>> {
    let mut vars = BTreeMap::new();
    let pairs = args(v)?;
    if pairs.len() > MAX_ENV {
        return Err(invalid());
    }
    for pair in pairs {
        let [k, v] = args(pair)? else {
            return Err(invalid());
        };
        let name = text(k)?;
        if name.is_empty()
            || name.contains('=')
            || vars.insert(name.into(), text(v)?.into()).is_some()
        {
            return Err(invalid());
        }
    }
    Ok(vars)
}

pub(super) fn split(fields: &[Value]) -> io::Result<(Settings, &Value)> {
    let [root, home, git, node, bundle, vars, last] = fields else {
        return Err(invalid());
    };
    let settings = Settings {
        root: path(root)?,
        home: path(home)?,
        git: path(git)?,
        node: if node.is_null() {
            Default::default()
        } else {
            path(node)?
        },
        bundle: path(bundle)?,
        env: env(vars)?,
    };
    Ok((settings, last))
}

pub(super) fn request(tag: u8, fields: &[Value], private: bool) -> io::Result<Request> {
    let (settings, last) = split(fields)?;
    if tag == super::NATIVE {
        let (op, hook) = native::Operation::decode(last, private)?;
        return Ok(Request::Native { settings, op, hook });
    }
    if tag == INTEND {
        // Only SessionStart's original, unpinned Prepare (032 D16).
        let hook = squeal_hooks::Hook::decode(last).map_err(|_| invalid())?;
        let squeal_hooks::Action::Prepare(prepare) = &hook.action else {
            return Err(invalid());
        };
        if prepare.generation.is_some()
            || !matches!(prepare.event, squeal_hooks::Event::Start { .. })
        {
            return Err(invalid());
        }
        return Ok(Request::Intend { settings, hook });
    }
    if tag == BIND {
        let [harness, phase] = args(last)? else {
            return Err(invalid());
        };
        let harness = match text(harness)? {
            "pi" => squeal_hooks::Harness::Pi,
            "opencode" => squeal_hooks::Harness::OpenCode,
            _ => return Err(invalid()),
        };
        js(harness)?;
        let phase = crate::socket::BindPhase::parse(text(phase)?).ok_or_else(invalid)?;
        return Ok(Request::Bind {
            settings,
            harness,
            phase,
        });
    }
    if tag == super::RESUME || tag == super::STATS {
        return match last {
            Value::Null if tag == super::STATS => Ok(Request::Differs(settings)),
            Value::Null => Ok(Request::Resume { settings }),
            _ => Err(invalid()),
        };
    }
    if tag == REGISTER {
        let replace = match last {
            Value::Null => None,
            id => Some(registration(id)?),
        };
        return Ok(Request::Register { settings, replace });
    }
    OpenCheck::decode(settings, last)
}

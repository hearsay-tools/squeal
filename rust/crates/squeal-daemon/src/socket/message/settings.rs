//! Register and native operations share six literal fields. Only the last slot differs.
use super::{REGISTER, Request, Value, args, invalid, path, registration, text, transport, utf8};
use crate::socket::{Settings, native};
use squeal_hooks::{Harness, Hook, Lifecycle};
use squeal_json::array;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io;

const MAX_ENV: usize = 2048;

impl Settings {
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
            utf8(&self.node)?,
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
        node: path(node)?,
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
    if tag == REGISTER {
        let replace = match last {
            Value::Null => None,
            id => Some(registration(id)?),
        };
        return Ok(Request::Register { settings, replace });
    }
    let hook = Hook::decode_lifecycle(last).map_err(|_| invalid())?;
    if !matches!(hook.action, Lifecycle::Open { .. })
        || !matches!(
            hook.harness,
            Harness::ClaudeCode | Harness::Codex | Harness::Antigravity
        )
    {
        return Err(invalid());
    }
    Ok(Request::HookOpen { settings, hook })
}

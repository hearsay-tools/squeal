//! The start handshake. Policy and adapter options are ordered JSON, including the
//! runner-specific project. No local environment or version is read here.
use squeal_json::{JsString, Object, Value, object};
use std::collections::BTreeMap;

use crate::{
    HostRunner, Member, Message, Method, WireError, WireError::Invalid, integer, record, text,
};

#[derive(Clone, Debug, PartialEq)]
pub struct HostStart {
    pub protocol: i64,
    pub version: JsString,
    pub runner: HostRunner,
    pub options: Value,
    pub policy: Value,
}

impl HostStart {
    pub fn request(self, id: i64) -> Message {
        Message::Request {
            id,
            method: Method::Start,
            args: vec![object! {
                "protocol" => self.protocol, "version" => self.version,
                "runner" => self.runner.as_str(),
                "options" => self.options, "policy" => self.policy,
            }],
        }
    }
}

impl TryFrom<&Value> for HostStart {
    type Error = WireError;

    fn try_from(v: &Value) -> Result<Self, WireError> {
        Ok(Self {
            protocol: integer(&v["protocol"], "start.protocol")?,
            version: text(&v["version"], "start.version")?,
            runner: HostRunner::try_from(v["runner"].as_str().ok_or(Invalid("start.runner"))?)?,
            options: record(&v["options"], "start.options")?,
            policy: record(&v["policy"], "start.policy")?,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct HostStarted {
    pub protocol: i64,
    pub version: JsString,
    pub host: Host,
    pub adapter: Adapter,
    pub values: HostValues,
    pub root_stat: Option<RootStat>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Host {
    pub pid: i64,
    pub node_version: JsString,
    pub platform: JsString,
    pub arch: JsString,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Adapter {
    pub name: JsString,
    pub adapter_version: JsString,
    pub focuses: bool,
    pub members: Vec<Member>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HostValues {
    pub omitted_test_files: i64,
    pub left_out: Option<LeftOut>,
    pub widths: Value,
    /// A process-scoped input moved while the host loaded it.
    pub restart_host: bool,
    /// Files that a configuration read as it was loaded, by the blob id that it
    /// did; `None` where nothing was.
    pub read_as: BTreeMap<String, Option<String>>,
    /// Of `read_as`, files that are no input: the configuration's own doing
    /// changed them. A change now is somebody's edit.
    pub settled: Vec<String>,
    /// What the load of a configuration moved itself, for the next process.
    pub loads: Option<Value>,
}

/// How many of the omitted files are left out for a reason, by reason.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeftOut {
    /// By the policy, `vitest.exclude`.
    pub excluded: i64,
    /// Typecheck files, which Squeal does not run.
    pub typecheck: i64,
}

impl HostValues {
    /// How many files the listing leaves out, all for a reason. None when it
    /// also lacks files that no reason explains: that listing is not whole.
    pub fn left_out(&self) -> Option<usize> {
        let known = self.left_out.map_or(Some(0), |l| {
            (l.excluded >= 0 && l.typecheck >= 0)
                .then(|| l.excluded.checked_add(l.typecheck))
                .flatten()
        });
        known
            .filter(|n| *n == self.omitted_test_files)
            .and_then(|n| n.try_into().ok())
    }
}

/// Node stat numbers may be larger than MAX_SAFE_INTEGER.
#[derive(Clone, Debug, PartialEq)]
pub struct RootStat {
    pub dev: f64,
    pub ino: f64,
}

impl TryFrom<&Value> for HostValues {
    type Error = WireError;

    fn try_from(v: &Value) -> Result<Self, WireError> {
        Ok(Self {
            omitted_test_files: integer(&v["omittedTestFiles"], "values.omittedTestFiles")?,
            left_out: match v.get("leftOut") {
                None => None,
                Some(l) => Some(LeftOut {
                    excluded: integer(&l["excluded"], "values.leftOut.excluded")?,
                    typecheck: integer(&l["typecheck"], "values.leftOut.typecheck")?,
                }),
            },
            widths: v.get("widths").ok_or(Invalid("values.widths"))?.clone(),
            restart_host: v["restartHost"] == Value::Bool(true),
            read_as: read_as(v.get("readAs"))?,
            settled: settled(v.get("settled"))?,
            loads: v
                .get("loads")
                .map(|v| record(v, "values.loads"))
                .transpose()?,
        })
    }
}

impl From<HostValues> for Value {
    fn from(v: HostValues) -> Self {
        let mut out = Object::new();
        out.insert("omittedTestFiles", v.omitted_test_files);
        if let Some(l) = v.left_out {
            out.insert(
                "leftOut",
                object! {"excluded" => l.excluded, "typecheck" => l.typecheck},
            );
        }
        out.insert("widths", v.widths);
        if v.restart_host {
            out.insert("restartHost", true);
        }
        if !v.read_as.is_empty() {
            let mut read = Object::new();
            for (name, hash) in v.read_as {
                read.insert(name, hash.map_or(Value::Null, Value::from));
            }
            out.insert("readAs", read);
        }
        if !v.settled.is_empty() {
            let names = v.settled.into_iter().map(Value::from);
            out.insert("settled", names.collect::<Vec<_>>());
        }
        if let Some(loads) = v.loads {
            out.insert("loads", loads);
        }
        out.into()
    }
}

fn settled(v: Option<&Value>) -> Result<Vec<String>, WireError> {
    const AT: WireError = Invalid("values.settled");
    let Some(v) = v else {
        return Ok(vec![]);
    };
    let names = v.as_array().ok_or(AT)?.iter();
    names
        .map(|name| name.as_str().map(|s| s.to_string()).ok_or(AT))
        .collect()
}

fn read_as(v: Option<&Value>) -> Result<BTreeMap<String, Option<String>>, WireError> {
    const AT: WireError = Invalid("values.readAs");
    let Some(v) = v else {
        return Ok(BTreeMap::new());
    };
    let pairs = v.as_object().ok_or(AT)?.iter().map(|(name, hash)| {
        let hash = match hash {
            Value::Null => None,
            hash => Some(hash.as_str().ok_or(AT)?.to_owned()),
        };
        Ok((name.to_string(), hash))
    });
    pairs.collect()
}

fn stat_number(v: &Value) -> Result<f64, WireError> {
    match v {
        Value::Int(n) => Ok(*n as f64),
        Value::Real(n) if n.is_finite() => Ok(*n),
        _ => Err(Invalid("rootStat")),
    }
}

impl TryFrom<&Value> for HostStarted {
    type Error = WireError;

    fn try_from(v: &Value) -> Result<Self, WireError> {
        let host = &v["host"];
        let adapter = &v["adapter"];
        let mut members = Vec::new();
        for member in adapter["members"]
            .as_array()
            .ok_or(Invalid("adapter.members"))?
        {
            members.push(Member::try_from(
                member.as_str().ok_or(Invalid("adapter.member"))?,
            )?);
        }
        Ok(Self {
            protocol: integer(&v["protocol"], "started.protocol")?,
            version: text(&v["version"], "started.version")?,
            host: Host {
                pid: integer(&host["pid"], "host.pid")?,
                node_version: text(&host["nodeVersion"], "host.nodeVersion")?,
                platform: text(&host["platform"], "host.platform")?,
                arch: text(&host["arch"], "host.arch")?,
            },
            adapter: Adapter {
                name: text(&adapter["name"], "adapter.name")?,
                adapter_version: text(&adapter["adapterVersion"], "adapter.adapterVersion")?,
                focuses: adapter["focuses"]
                    .as_bool()
                    .ok_or(Invalid("adapter.focuses"))?,
                members,
            },
            values: HostValues::try_from(&v["values"])?,
            root_stat: match v.get("rootStat") {
                None => None,
                Some(root) => Some(RootStat {
                    dev: stat_number(&root["dev"])?,
                    ino: stat_number(&root["ino"])?,
                }),
            },
        })
    }
}

impl From<HostStarted> for Value {
    fn from(v: HostStarted) -> Self {
        let mut out = Object::new();
        out.insert("protocol", v.protocol);
        out.insert("version", v.version);
        out.insert(
            "host",
            object! {
                "pid" => v.host.pid, "nodeVersion" => v.host.node_version,
                "platform" => v.host.platform, "arch" => v.host.arch,
            },
        );
        out.insert(
            "adapter",
            object! {
                "name" => v.adapter.name, "adapterVersion" => v.adapter.adapter_version,
                "focuses" => v.adapter.focuses,
                "members" => v.adapter.members.into_iter().map(Member::as_str).collect::<Vec<_>>(),
            },
        );
        out.insert("values", v.values);
        if let Some(root) = v.root_stat {
            out.insert(
                "rootStat",
                object! {"dev" => stat_value(root.dev), "ino" => stat_value(root.ino)},
            );
        }
        out.into()
    }
}

fn stat_value(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() <= squeal_json::MAX_SAFE_INTEGER as f64 {
        Value::Int(n as i64)
    } else {
        Value::Real(n)
    }
}

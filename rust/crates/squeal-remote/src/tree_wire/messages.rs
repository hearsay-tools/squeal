use super::text;
use squeal_json::{JsString, Object, Value, object};

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct InstallAnswer {
    pub ran: bool,
    pub command: Option<JsString>,
    pub again: bool,
}
impl InstallAnswer {
    pub fn json(&self) -> Value {
        let mut o = Object::new();
        o.insert("ran", self.ran);
        o.insert("command", self.command.as_ref());
        if self.again {
            o.insert("again", true)
        }
        o.into()
    }
    pub fn from_json(v: &Value) -> Result<Self, String> {
        Ok(Self {
            ran: v["ran"].as_bool().ok_or("expected install ran")?,
            command: if v["command"].is_null() {
                None
            } else {
                Some(text(v, "command")?)
            },
            again: v["again"].as_bool() == Some(true),
        })
    }
}

#[derive(Debug, Clone, Eq, Hash, PartialEq)]
pub struct TestFileRef {
    pub project: JsString,
    pub path: JsString,
}
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RemoteRecord {
    pub test_file: TestFileRef,
    pub record: JsString,
}
impl RemoteRecord {
    pub fn json(&self) -> Value {
        object! {
            "testFile" => object! {"project" => &self.test_file.project, "path" => &self.test_file.path},
            "record" => &self.record,
        }
    }
    pub fn from_json(v: &Value) -> Result<Self, String> {
        let file = &v["testFile"];
        Ok(Self {
            test_file: TestFileRef {
                project: text(file, "project")?,
                path: text(file, "path")?,
            },
            record: text(v, "record")
                .map_err(|why| format!("its remote record does not decode: {why}"))?,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HostCore {
    pub node_version: JsString,
    pub platform: JsString,
    pub arch: JsString,
    pub installed_dependencies: JsString,
    pub env: Object,
    /// What the recorder says of the settings in the tree's `.git` (032-1263).
    pub git_settings: Option<JsString>,
}
impl HostCore {
    pub fn json(&self) -> Value {
        let mut core = object! {
            "nodeVersion" => &self.node_version,
            "platform" => &self.platform,
            "arch" => &self.arch,
            "installedDependencies" => &self.installed_dependencies,
            "env" => self.env.clone(),
        };
        if let (Value::Object(core), Some(settings)) = (&mut core, &self.git_settings) {
            core.insert("gitSettings", settings);
        }
        core
    }
    pub fn from_json(v: &Value) -> Result<Self, String> {
        let env = v["env"]
            .as_object()
            .filter(|o| o.iter().all(|(_, v)| v.as_js_str().is_some()))
            .ok_or("runner host: expected string environment")?;
        Ok(Self {
            node_version: text(v, "nodeVersion")?,
            platform: text(v, "platform")?,
            arch: text(v, "arch")?,
            installed_dependencies: text(v, "installedDependencies")?,
            env: env.clone(),
            git_settings: v["gitSettings"].as_js_str().cloned(),
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TreeAnswer {
    pub missing: Vec<JsString>,
}
impl TreeAnswer {
    pub fn json(&self) -> Value {
        object! {"missing"=>&self.missing}
    }
    pub fn from_json(v: &Value) -> Result<Self, String> {
        let missing = v["missing"]
            .as_array()
            .ok_or("runner host: expected missing files")?
            .iter()
            .map(|p| {
                p.as_js_str()
                    .cloned()
                    .ok_or("runner host: expected a missing path")
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { missing })
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WireLog {
    pub name: JsString,
    pub data: JsString,
}
impl WireLog {
    pub fn json(&self) -> Value {
        object! {"name"=>&self.name,"data"=>&self.data}
    }
    pub fn from_json(v: &Value) -> Result<Self, String> {
        Ok(Self {
            name: text(v, "name")?,
            data: text(v, "data")?,
        })
    }
}

/// The extra fields alongside a runner's ordinary RunOptions. Optional
/// lists distinguish an older host from an explicit empty answer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RemoteRunOptions {
    pub expected: Option<Object>,
    pub alive: Option<f64>,
    pub admitted: bool,
    pub admit_token: Option<JsString>,
    pub coverage_format: Option<squeal_keys::files::ObjectFormat>,
    pub created_by_run: Option<Vec<JsString>>,
}
impl RemoteRunOptions {
    pub fn json(&self) -> Value {
        use squeal_keys::files::ObjectFormat;
        let mut o = Object::new();
        if let Some(expected) = &self.expected {
            o.insert("expected", expected.clone())
        }
        if let Some(alive) = self.alive {
            o.insert("alive", alive)
        }
        if self.admitted {
            o.insert("admitted", true)
        }
        if let Some(token) = &self.admit_token {
            o.insert("admitToken", token)
        }
        if let Some(format) = self.coverage_format {
            o.insert(
                "coverageFormat",
                match format {
                    ObjectFormat::Sha1 => "sha1",
                    ObjectFormat::Sha256 => "sha256",
                },
            )
        }
        if let Some(paths) = &self.created_by_run {
            o.insert("createdByRun", paths)
        }
        o.into()
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RemoteRunReply {
    pub refused: Option<Vec<JsString>>,
    pub unadmitted: bool,
    pub proof: Option<Object>,
    pub logs: Option<Vec<WireLog>>,
    pub coverage: Option<Vec<RemoteRecord>>,
    pub unsynced: Option<Vec<JsString>>,
    pub unmade_runtime: Option<Vec<JsString>>,
}
impl RemoteRunReply {
    pub fn json(&self) -> Value {
        let mut o = Object::new();
        if let Some(paths) = &self.refused {
            o.insert("refused", paths)
        }
        if self.unadmitted {
            o.insert("unadmitted", true)
        }
        if let Some(proof) = &self.proof {
            o.insert("proof", proof.clone())
        }
        if let Some(logs) = &self.logs {
            o.insert("logs", logs.iter().map(WireLog::json).collect::<Vec<_>>())
        }
        if let Some(records) = &self.coverage {
            o.insert(
                "coverage",
                records.iter().map(RemoteRecord::json).collect::<Vec<_>>(),
            )
        }
        if let Some(paths) = &self.unsynced {
            o.insert("unsynced", paths)
        }
        if let Some(paths) = &self.unmade_runtime {
            o.insert("unmadeRuntime", paths)
        }
        o.into()
    }
}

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
        object! {"testFile"=> object!{"project"=>&self.test_file.project,"path"=>&self.test_file.path}, "record"=> &self.record}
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
}
impl HostCore {
    pub fn json(&self) -> Value {
        object! {"nodeVersion"=>&self.node_version,"platform"=>&self.platform,"arch"=>&self.arch,"installedDependencies"=>&self.installed_dependencies,"env"=>self.env.clone()}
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
        })
    }
}

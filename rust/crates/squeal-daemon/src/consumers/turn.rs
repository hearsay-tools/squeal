//! Turn facts, not eligibility policy. Keep a missing key map distinct from
//! a recorded null key. A prompt explicitly resets holds, not an idle wake.
use super::{Pin, Slot};
use rusqlite::{Result, Transaction};
use squeal_json::{JsString, Object, Value, object};

#[derive(Clone, Default, PartialEq)]
pub struct Idle {
    pub files: Vec<JsString>,
    pub new_files: bool,
    pub keys: Option<Vec<(JsString, Option<JsString>)>>,
    pub revision: Option<i64>,
    pub handoff_at: Option<i64>,
}

#[derive(Clone, PartialEq)]
pub struct Turn {
    /// None means in-turn, not the initial idle state.
    pub idle: Option<Idle>,
    pub holds: i64,
}
impl Turn {
    pub(super) fn decode(value: Option<&Value>) -> Self {
        let v = value.unwrap_or(&Value::Null);
        let idle = (v["turn"] != "in-turn").then(|| Idle {
            files: v["testFiles"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_js_str)
                .cloned()
                .collect(),
            new_files: v["newTestFiles"].as_bool() == Some(true),
            keys: v["keys"].as_object().map(|o| {
                o.iter()
                    .filter_map(|(k, v)| match v {
                        Value::Null => Some((k.clone(), None)),
                        Value::String(s) => Some((k.clone(), Some(s.clone()))),
                        _ => None,
                    })
                    .collect()
            }),
            revision: v["revision"].as_i64(),
            handoff_at: v["handoff"]["at"].as_i64(),
        });
        Self {
            idle,
            holds: v["stopHolds"].as_i64().unwrap_or_default().max(0),
        }
    }
    pub(super) fn encode(self) -> Value {
        let mut row = Object::new();
        if let Some(idle) = self.idle {
            row.insert("turn", "idle");
            row.insert("testFiles", idle.files);
            row.insert("newTestFiles", idle.new_files);
            if let Some(keys) = idle.keys {
                row.insert("keys", keys.into_iter().collect::<Object>());
            }
            if let Some(n) = idle.revision {
                row.insert("revision", n);
            }
            if let Some(at) = idle.handoff_at {
                row.insert("handoff", object! {"at"=>at});
            }
        } else {
            row.insert("turn", "in-turn");
        }
        if self.holds > 0 {
            row.insert("stopHolds", self.holds);
        }
        row.into()
    }
}
impl Pin {
    pub fn turn(&self, tx: &Transaction<'_>) -> Result<Turn> {
        Ok(Turn::decode(self.read(tx, Slot::Turn)?.stored()))
    }
}

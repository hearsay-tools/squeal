//! The sink names the result it applied, independently of transitions or the
//! current inventory. Each meta family ages by its own last change.
use super::*;
use squeal_json::{JsString, Object, object};

const KEPT: usize = 1024;

struct Recent {
    name: String,
    entries: HashMap<JsString, (usize, Value)>,
    next: usize,
    changed: bool,
}

impl Recent {
    fn read(tx: &Transaction<'_>, name: String, valid: fn(&Value) -> bool) -> Result<Self> {
        let mut entries = HashMap::new();
        if let Some(Value::Object(map)) = remote::read(tx, &name)? {
            for (id, value) in map.iter().filter(|(_, v)| valid(v)) {
                entries.insert(id.clone(), (entries.len(), value.clone()));
            }
        }
        Ok(Self {
            name,
            next: entries.len(),
            entries,
            changed: false,
        })
    }

    fn get(&self, id: &JsString) -> Option<&Value> {
        self.entries.get(id).map(|(_, v)| v)
    }

    fn set(&mut self, id: JsString, value: Option<Value>) {
        if self.get(&id) == value.as_ref() {
            return;
        }
        self.changed = true;
        if let Some(value) = value {
            self.entries.insert(id, (self.next, value));
            self.next += 1;
        } else {
            self.entries.remove(&id);
        }
    }

    fn save(self, tx: &Transaction<'_>) -> Result<()> {
        if self.changed {
            let mut rows: Vec<_> = self.entries.into_iter().collect();
            rows.sort_unstable_by_key(|(_, (position, _))| *position);
            let skip = rows.len().saturating_sub(KEPT);
            let newest: Object = rows
                .into_iter()
                .skip(skip)
                .map(|(id, (_, v))| (id, v))
                .collect();
            remote::put(tx, &self.name, newest.into())?;
        }
        Ok(())
    }
}

fn number(v: &Value) -> bool {
    matches!(v, Value::Real(_) | Value::Int(_))
}

fn identity(file: &TestFileRef, check: &Check) -> JsString {
    let kind = if *check == Check::File {
        "file"
    } else {
        "test"
    };
    let mut id = JsString::from(format!("{kind}\0{}\0{}\0", file.project, file.path));
    if let Check::Test(name) = check {
        id.push_js(name);
    }
    id
}

pub(super) struct Failures {
    keys: Recent,
    producers: Recent,
}

impl Failures {
    pub fn read(tx: &Transaction<'_>, wt: &str) -> Result<Self> {
        Ok(Self {
            keys: Recent::read(tx, format!("failure-keys:{wt}"), |v| {
                v.as_js_str().is_some()
            })?,
            producers: Recent::read(tx, format!("failure-producers:{wt}"), |v| {
                v["runId"].as_js_str().is_some() && number(&v["recordedAt"])
            })?,
        })
    }

    pub fn applied(&mut self, file: &TestFileRef, states: &[State], key: &str, run: &str, at: i64) {
        for s in states {
            if s.outcome == Outcome::Unknown {
                continue;
            }
            let id = identity(file, &s.check);
            let failed = s.outcome == Outcome::Fail;
            self.keys.set(id.clone(), failed.then(|| key.into()));
            self.producers
                .set(id, failed.then(|| object! {"runId"=>run, "recordedAt"=>at}));
        }
    }

    pub fn save(self, tx: &Transaction<'_>) -> Result<()> {
        self.keys.save(tx)?;
        self.producers.save(tx)
    }
}

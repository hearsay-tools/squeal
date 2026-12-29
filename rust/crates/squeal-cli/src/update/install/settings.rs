//! Only a hook or package registration belongs to Squeal. On a modified
//! document, compute the rollback from today's bytes, not yesterday's backup.
//! The shell records array edits. Older Rust versions recorded only the
//! original Pi/OpenCode file and always installed the `current` source.
use super::{Node, Node::*, Paths, Plan, Result, Target, history::Originals};
use squeal_json::{Object, Value, parse, to_string, to_string_pretty};
use std::path::{Path, PathBuf};

fn document(node: &Node) -> Result<Object> {
    match node {
        Missing => Ok(Object::new()),
        File(bytes, _) => parse(std::str::from_utf8(bytes)?)?
            .as_object()
            .cloned()
            .ok_or_else(|| "expected an object".into()),
        Link(_) => Err("refusing to replace config symlink".into()),
    }
}

fn write(doc: Object, now: &Node) -> Node {
    let (pretty, newline, mode) = match now {
        File(b, m) => (
            b[..b.len().saturating_sub(1)].contains(&b'\n'),
            b.ends_with(b"\n"),
            *m,
        ),
        _ => (true, true, 0o600),
    };
    let value = Value::Object(doc);
    let mut text = if pretty {
        to_string_pretty(&value)
    } else {
        to_string(&value)
    };
    if newline {
        text.push('\n');
    }
    File(text.into_bytes(), mode)
}

fn set(doc: &mut Object, key: &str, value: Value, remove: bool) {
    if remove {
        *doc = doc
            .iter()
            .filter(|(k, _)| k.as_str() != Some(key))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
    } else {
        doc.insert(key, value);
    }
}

fn source(item: &Value, pi: bool) -> Option<&str> {
    item.as_str().or_else(|| {
        if pi {
            item["source"].as_str()
        } else {
            item[0].as_str()
        }
    })
}
fn point(item: &mut Value, target: &str) {
    match item {
        Value::Object(o) => o.insert("source", target),
        Value::Array(a) => a[0] = target.into(),
        _ => *item = target.into(),
    }
}

struct Package<'a> {
    pi: bool,
    path: &'a Path,
    base: PathBuf,
}
impl<'a> Package<'a> {
    fn new(paths: &'a Paths, pi: bool) -> Self {
        let path = if pi { &paths.pi } else { &paths.open };
        let base = paths.data.join(if pi { "pi" } else { "opencode" });
        Self { pi, path, base }
    }
    fn field(&self) -> &'static str {
        if self.pi { "packages" } else { "plugin" }
    }
    fn target(&self) -> String {
        format!(
            "{}{}/current",
            if self.pi { "" } else { "file:" },
            self.base.display()
        )
    }
    fn ours(&self, item: &Value) -> bool {
        source(item, self.pi).is_some_and(|s| {
            if self.pi {
                let dir = self.path.parent().unwrap().join(s);
                dir.parent().and_then(|d| d.canonicalize().ok()).as_deref() == Some(&self.base)
            } else {
                s.strip_prefix("file:").and_then(|p| Path::new(p).parent()) == Some(&self.base)
            }
        })
    }
    fn register(&self, now: &Node, tracked: bool) -> Result<Option<Node>> {
        let mut doc = document(now)?;
        let key = self.field();
        let mut items = match doc.get(key) {
            None => vec![],
            Some(v) => v.as_array().ok_or("expected plugin array")?.to_vec(),
        };
        let target = self.target();
        let mut found = false;
        items.retain_mut(|item| {
            if !self.ours(item) {
                return true;
            }
            if found {
                return false;
            }
            found = true;
            point(item, &target);
            true
        });
        if !found {
            if self.pi || tracked {
                return Ok(None);
            }
            items.push(target.into());
        }
        if doc.get(key).and_then(Value::as_array) == Some(&items) {
            return Ok(None);
        }
        doc.insert(key, items);
        Ok(Some(write(doc, now)))
    }
    // A Rust registration replaces the first matching source in place.
    // Preserve the options an owner appended to that source since then.
    fn undo(&self, doc: &mut Object, original: &Node) -> Result<bool> {
        let key = self.field();
        let Some(items) = doc.get(key).and_then(Value::as_array) else {
            return Ok(false);
        };
        let target = self.target();
        let Some(at) = items
            .iter()
            .position(|v| source(v, self.pi) == Some(&target))
        else {
            return Ok(false);
        };
        let old = document(original)?;
        let mut items = items.to_vec();
        let mut displaced = old
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
            .filter(|(_, v)| self.ours(v));
        if let Some((_, first)) = displaced.next() {
            point(&mut items[at], source(first, self.pi).unwrap());
            for (i, v) in displaced {
                if !items.contains(v) {
                    items.insert(i.min(items.len()), v.clone());
                }
            }
        } else {
            items.remove(at);
        }
        let remove = items.is_empty() && old.get(key).is_none();
        set(doc, key, items.into(), remove);
        Ok(true)
    }
}

// Mirror install.sh's unregister. A missing entry is the user's removal,
// not an invitation to put the displaced one back.
fn subtract(doc: &mut Object, edit: &Value) -> Result<()> {
    let key = edit["key"].as_str().ok_or("invalid settings record")?;
    let Some(items) = doc.get(key).and_then(Value::as_array) else {
        return Ok(());
    };
    let mut next = items.to_vec();
    // The shell pins a versioned Pi path instead of `current`. Its options
    // can change while the path still identifies the installed package.
    let mut package = None;
    for v in edit["added"].as_array().ok_or("invalid settings record")? {
        if let Some(i) = next.iter().position(|x| {
            x == v
                || (key == "packages"
                    && source(v, true).is_some()
                    && source(v, true) == source(x, true))
        }) {
            let item = next.remove(i);
            if key == "packages" && item != *v {
                package = Some(item);
            }
        }
    }
    if next.len() == items.len() {
        return Ok(());
    }
    for pair in edit["removed"]
        .as_array()
        .ok_or("invalid settings record")?
    {
        let i = pair[0].as_i64().ok_or("invalid settings record")? as usize;
        let mut restored = pair[1].clone();
        if let (Some(mut item), Some(path)) = (package.take(), source(&restored, true)) {
            point(&mut item, path);
            restored = item;
        }
        if !next.contains(&restored) {
            next.insert(i.min(next.len()), restored);
        }
    }
    let remove = next.is_empty() && edit["created"] == Value::Bool(true);
    set(doc, key, next.into(), remove);
    Ok(())
}

pub(super) fn undo(
    paths: &Paths,
    path: &Path,
    now: &Node,
    original: &Node,
    record: Option<&Value>,
) -> Result<Option<Node>> {
    let package = [true, false]
        .into_iter()
        .map(|pi| Package::new(paths, pi))
        .find(|p| p.path == path);
    if package.is_none() && record.is_none() {
        return Ok(None);
    }
    let mut doc = document(now)?;
    let before = doc.clone();
    let rust = match package {
        Some(p) => p.undo(&mut doc, original)?,
        None => false,
    };
    if !rust && let Some(record) = record {
        for edit in record["edits"]
            .as_array()
            .ok_or("invalid settings record")?
        {
            if let Some(group) = edit["group"].as_str() {
                let Some(mut nested) = doc.get(group).and_then(Value::as_object).cloned() else {
                    continue;
                };
                if nested.is_empty() {
                    continue;
                }
                subtract(&mut nested, edit)?;
                let remove = nested.is_empty() && record["newGroup"] == Value::Bool(true);
                set(&mut doc, group, Value::Object(nested), remove);
            } else {
                subtract(&mut doc, edit)?;
            }
        }
    }
    Ok(Some(if doc == before {
        now.clone()
    } else if doc.is_empty() && original == &Missing {
        Missing
    } else {
        write(doc, now)
    }))
}

pub(super) fn plan(paths: &Paths, plan: &mut Plan, originals: &Originals) -> Result<()> {
    for pi in [true, false] {
        let p = Package::new(paths, pi);
        if !p.base.is_dir() {
            continue;
        }
        let path = p.path;
        if !pi
            && !originals.contains_key(path)
            && ["opencode.jsonc", "config.json"]
                .iter()
                .any(|name| originals.contains_key(&path.with_file_name(name)))
        {
            // install.sh can have selected a secondary OpenCode document.
            continue;
        }
        let now = Node::read(path)?;
        if let Some(after) = p
            .register(&now, originals.contains_key(path))
            .map_err(|e| format!("{}: {e}", path.display()))?
        {
            plan.insert(path.to_owned(), Target::Settings { before: now, after });
        }
    }
    Ok(())
}

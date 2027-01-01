//! SharedPaths encodings (src/core/keys/shared-paths.ts). Decode one meta key at a time.
use squeal_engine::paths::PathTable;
use squeal_json::{Object, Value, parse, to_string};
use squeal_keys::js::{compare_utf16, sort_utf16};
use std::{collections::HashMap, io};

#[derive(Clone, Copy, Eq, PartialEq, Hash)]
pub(super) enum Family {
    Reads,
    Direct,
    Modules,
    Startup,
    Outside,
    Globs,
    Recursive,
}
use Family::*;

impl Family {
    fn prefix(self) -> &'static str {
        match self {
            Reads => "observed.",
            Direct => "observedDirect.",
            Modules => "observedModules.",
            Startup => "observedStartup.",
            // The same outside the worktree. Another version stops at such a
            // name in the list above, and it can be at this store too (032-1360).
            Outside => "dev.inventory.outside.",
            Globs => "globListings.",
            // A marker alone cannot say whether future descendants should join it.
            Recursive => "dev.inventory.recursive.",
        }
    }

    pub fn key(self, project: &str) -> String {
        format!("{}{project}", self.prefix())
    }

    pub fn identify(key: &str) -> Option<(Self, &str)> {
        [Reads, Direct, Modules, Startup, Outside, Globs, Recursive]
            .into_iter()
            .find_map(|f| key.strip_prefix(f.prefix()).map(|project| (f, project)))
    }

    /// What runs read. The engine keeps a name here that it cannot use out of
    /// the closure (032-546), so it fails neither a load nor a merge.
    pub fn any_name(self) -> bool {
        matches!(self, Reads | Direct | Modules | Outside)
    }

    /// One list for a project, under no name.
    pub fn of_project(self) -> bool {
        matches!(self, Startup | Outside)
    }

    pub fn decode(self, raw: &str) -> io::Result<Entries> {
        let parsed = parse(raw).map_err(io::Error::other)?;
        let mut table = PathTable::default();
        let mut read = |items: &Value| {
            let mut paths = Vec::new();
            for item in array(items)? {
                let path = text(item)?;
                match (self, directory(path)) {
                    _ if self.any_name() => (),
                    (Globs | Recursive, Some("")) if path == "./" => (),
                    (Globs | Recursive, Some(dir)) => {
                        table.intern(dir.as_bytes())?;
                    }
                    (Globs | Recursive, None) => return Err(invalid()),
                    _ => {
                        table.intern(path.as_bytes())?;
                    }
                }
                paths.push(path.to_owned());
            }
            sort_utf16(&mut paths);
            paths.dedup();
            Ok(paths)
        };
        if self.of_project() {
            return Ok(HashMap::from([(String::new(), read(&parsed)?)]));
        }
        let mut entries = Entries::new();
        for (name, value) in parsed.as_object().ok_or_else(invalid)?.iter() {
            let name = name.as_str().ok_or_else(invalid)?;
            let paths = read(value)?;
            entries.insert(name.to_owned(), paths);
        }
        for name in entries.keys().filter(|_| !self.any_name()) {
            table.intern(name.as_bytes())?;
        }
        Ok(entries)
    }

    pub fn encode(self, mut entries: Entries) -> String {
        if self.of_project() {
            return to_string(&Value::from(entries.remove("").unwrap_or_default()));
        }
        let mut sorted = entries.into_iter().collect::<Vec<_>>();
        sorted.sort_by(|a, b| compare_utf16(&a.0, &b.0));
        to_string(&Value::Object(sorted.into_iter().collect::<Object>()))
    }
}

pub(super) type Entries = HashMap<String, Vec<String>>;

pub(super) fn directory(path: &str) -> Option<&str> {
    if path == "./" {
        Some("")
    } else {
        path.strip_suffix('/')
    }
}

pub(super) fn marker(dir: &str) -> String {
    if dir.is_empty() {
        "./".into()
    } else {
        format!("{dir}/")
    }
}

pub(super) fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "invalid shared inventory inputs",
    )
}

pub(super) fn text(value: &Value) -> io::Result<&str> {
    value.as_str().ok_or_else(invalid)
}

pub(super) fn array(value: &Value) -> io::Result<&[Value]> {
    value.as_array().map(Vec::as_slice).ok_or_else(invalid)
}

use super::{MappedModule, PytestGraphOptions, derive_roots, site, stdlib_names};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum ImportMode {
    #[default]
    Prepend,
    Append,
    Importlib,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum SearchSource {
    Environment,
    Derived,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Location {
    Dir { dir: PathBuf, basedir: bool },
    Stdlib(&'static HashSet<&'static str>),
}
#[derive(Debug)]
pub struct SearchPath {
    pub locations: Vec<Location>,
    pub mapped: Vec<MappedModule>,
    pub source: SearchSource,
    pub notes: Vec<String>,
}

pub fn basedir(file: &Path) -> PathBuf {
    let mut at = file.parent().unwrap_or(file);
    while at.join("__init__.py").exists()
        && let Some(parent) = at.parent()
    {
        at = parent;
    }
    at.to_owned()
}

fn pin(options: &PytestGraphOptions) -> Option<String> {
    [&options.cwd, &options.root].into_iter().find_map(|dir| {
        let text = fs::read_to_string(dir.join(".python-version")).ok()?;
        text.lines().find_map(|line| {
            let s = line.trim_start();
            site::minor(s.strip_prefix("cpython-").unwrap_or(s))
        })
    })
}

/// Model pytest's path from normalized options and sorted absolute module paths.
/// Mark basedirs separately: the batch decides when and in which order they appear.
pub fn search_path(opts: &PytestGraphOptions, pytest_modules: &[PathBuf]) -> SearchPath {
    let cfg = opts.env.as_ref().and_then(|env| {
        fs::read_to_string(env.join("pyvenv.cfg"))
            .ok()
            .map(|text| (env, text))
    });
    let minor = cfg.as_ref().and_then(|(_, text)| site::version(text));
    let (source, roots) = if let Some((env, _)) = cfg {
        (
            SearchSource::Environment,
            site::roots(env, minor.as_deref()),
        )
    } else {
        (SearchSource::Derived, derive_roots(&opts.root))
    };
    let mut known = HashSet::from([opts.cwd.clone()]);
    let mut front = Vec::new();
    for path in opts.pythonpath.iter().rev() {
        if known.insert(path.clone()) {
            front.push(path.clone());
        }
    }
    let mut inserted = HashSet::new();
    let mut append = vec![];
    if opts.import_mode != ImportMode::Importlib {
        for path in pytest_modules {
            let base = basedir(path);
            if opts.import_mode == ImportMode::Prepend {
                inserted.insert(base.clone());
                if known.insert(base.clone()) {
                    front.push(base);
                }
            } else if known.insert(base.clone()) {
                append.push(Location::Dir {
                    dir: base,
                    basedir: true,
                });
            }
        }
    }
    let mut locations: Vec<_> = front
        .into_iter()
        .rev()
        .map(|dir| Location::Dir {
            basedir: inserted.contains(&dir),
            dir,
        })
        .collect();
    locations.push(Location::Dir {
        dir: opts.cwd.clone(),
        basedir: false,
    });
    locations.push(Location::Stdlib(stdlib_names(
        minor.or_else(|| pin(opts)).as_deref(),
    )));
    locations.extend(roots.pth_paths.into_iter().map(|dir| Location::Dir {
        dir,
        basedir: false,
    }));
    locations.extend(append);
    SearchPath {
        locations,
        mapped: roots.mapped,
        source,
        notes: roots.notes,
    }
}

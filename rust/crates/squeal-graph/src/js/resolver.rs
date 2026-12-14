use super::{
    GraphOptions, LoaderChain,
    glob::ALIASES,
    tsconfig::{Tsconfig, normalize, read_json, tsx_specifier},
};
use oxc_resolver::{ResolveContext, ResolveError, ResolveOptions, Resolver, TypesVersions};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

#[derive(Default)]
pub(super) struct Resolution {
    pub target: Option<PathBuf>,
    pub builtin: bool,
    pub reads: Vec<PathBuf>,
    pub candidates: Vec<PathBuf>,
    pub pair: Option<(PathBuf, PathBuf)>,
}

pub(super) fn installed(path: &Path) -> bool {
    path.components().any(|c| c.as_os_str() == "node_modules")
}

fn options(chain: &LoaderChain, rules: &GraphOptions, require: bool) -> ResolveOptions {
    let mut opts = ResolveOptions {
        builtin_modules: true,
        node_path: false,
        types_versions: TypesVersions::Ignore,
        condition_names: vec![
            "node".into(),
            if require { "require" } else { "import" }.into(),
        ],
        ..ResolveOptions::default()
    };
    opts.condition_names.extend_from_slice(&chain.conditions);
    let strings = |values: &[&str]| values.iter().map(|s| s.to_string()).collect();
    if chain.tsx {
        opts.extensions = rules.extensions.clone().unwrap_or_else(|| {
            strings(&[
                ".ts", ".tsx", ".mts", ".cts", ".js", ".mjs", ".cjs", ".json",
            ])
        });
        opts.extension_alias = rules.extension_alias.clone().unwrap_or_else(|| {
            ALIASES
                .iter()
                .map(|(ext, a)| (ext.to_string(), strings(a)))
                .collect()
        });
    } else if require {
        opts.extensions = strings(&[".js", ".json", ".node", ".ts", ".cts", ".mts"]);
    } else {
        opts.extensions.clear();
        opts.fully_specified = true;
    }
    // Oxc tries directory indexes only through the extension list. An
    // explicit empty extension puts the bare name first for both lookups
    // (files and indexes), without enabling directory lookup for Node ESM.
    if !opts.fully_specified && !opts.extensions.iter().any(String::is_empty) {
        opts.extensions.insert(0, String::new());
    }
    opts
}

/// One batch of resolutions. The graph retains only parsed modules and
/// compact edges between batches, never oxc's filesystem caches.
pub(super) struct Batch<'a> {
    root: &'a Path,
    import: Resolver,
    require: Resolver,
    tsx: bool,
    config: Tsconfig,
    scopes: HashMap<PathBuf, Option<PathBuf>>,
    formats: HashMap<PathBuf, bool>,
}

impl<'a> Batch<'a> {
    pub fn new(root: &'a Path, cwd: &Path, chain: &LoaderChain, rules: &GraphOptions) -> Self {
        let import = Resolver::new(options(chain, rules, false));
        let require = import.clone_with_options(options(chain, rules, true));
        let config = if chain.tsx {
            Tsconfig::from_cwd(root, cwd, rules.tsconfig_path.as_deref())
        } else {
            Tsconfig::default()
        };
        Self {
            root,
            import,
            require,
            config,
            tsx: chain.tsx,
            scopes: HashMap::new(),
            formats: HashMap::new(),
        }
    }

    fn scope(&mut self, from: &Path) -> Option<PathBuf> {
        self.scopes
            .entry(from.to_owned())
            .or_insert_with(|| {
                from.ancestors()
                    .map(|d| d.join("package.json"))
                    .find(|p| p.is_file())
            })
            .clone()
    }

    pub fn format(&mut self, path: &Path) -> (bool, Option<PathBuf>) {
        match path.extension().and_then(|e| e.to_str()) {
            _ if !self.tsx => (false, None),
            Some("cjs" | "cts") => (true, None),
            Some("mjs" | "mts") => (false, None),
            _ => {
                let manifest = self.scope(path.parent().unwrap());
                let commonjs = manifest.as_ref().is_none_or(|p| {
                    *self
                        .formats
                        .entry(p.clone())
                        .or_insert_with(|| read_json(p).is_none_or(|v| v["type"] != "module"))
                });
                (commonjs, manifest.filter(|p| self.inside(p)))
            }
        }
    }

    fn inside(&self, path: &Path) -> bool {
        path.strip_prefix(self.root)
            .is_ok_and(|rel| !rel.as_os_str().is_empty() && !installed(rel))
    }

    pub fn resolve(&mut self, dir: &Path, name: &str, require: bool) -> Resolution {
        let asked = if self.tsx {
            tsx_specifier(name, require)
        } else {
            name
        };
        let aliases = if installed(dir) {
            vec![]
        } else {
            self.config.candidates(asked)
        };
        let resolver = if require { &self.require } else { &self.import };
        let mut ctx = ResolveContext::default();
        let mut out = Resolution::default();
        let mut attempted = Vec::new();
        for candidate in aliases.iter().map(String::as_str).chain([asked]) {
            if candidate.starts_with(['.', '/']) {
                attempted.push(normalize(&dir.join(candidate)));
            }
            match resolver.resolve_with_context(dir, candidate, None, &mut ctx) {
                Ok(found) => {
                    if let Some(pkg) = found.package_json() {
                        ctx.file_dependencies.insert(pkg.realpath().to_owned());
                    }
                    out.target = Some(found.into_path_buf());
                    break;
                }
                Err(ResolveError::Builtin { .. }) => {
                    return Resolution {
                        builtin: true,
                        ..Default::default()
                    };
                }
                Err(_) => continue, // Unresolved: key the absent probes instead.
            }
        }
        if let Some(target) = &out.target
            && self.tsx
        {
            out.pair = Self::pair(asked, target, &resolver.options().extension_alias);
        }
        // An unsuccessful lookup (including an earlier alias in a fallback
        // list) reads the requested path's scope even without a result.
        for path in &attempted {
            if let Some(parent) = path.parent() {
                ctx.file_dependencies.extend(self.scope(parent));
                if out.target.is_none() {
                    self.probe_scope(parent, &mut ctx.missing_dependencies);
                }
            }
        }
        // enhanced-resolve reads the scope enclosing a searched install
        // directory too, including the root of a symlinked workspace.
        let installs: std::collections::HashSet<_> = ctx
            .file_dependencies
            .iter()
            .chain(&ctx.missing_dependencies)
            .filter_map(|path| {
                path.parent()?
                    .ancestors()
                    .find(|p| p.ends_with("node_modules"))
            })
            .filter_map(Path::parent)
            .filter(|dir| dir.starts_with(self.root))
            .map(Path::to_owned)
            .collect();
        for parent in installs {
            ctx.file_dependencies.extend(self.scope(&parent));
            if out.target.is_none() {
                self.probe_scope(&parent, &mut ctx.missing_dependencies);
            }
        }
        // Oxc attaches package reads to the first cache fill only. Include
        // importer and target scopes even when another lookup warmed them.
        ctx.file_dependencies.extend(self.scope(dir));
        if let Some(target) = &out.target
            && let Some(parent) = target.parent()
        {
            ctx.file_dependencies.extend(self.scope(parent));
        }
        out.reads
            .extend(self.config.files.iter().filter(|p| self.inside(p)).cloned());
        for file in ctx.file_dependencies {
            if !file.ends_with("package.json") {
                continue;
            }
            let path = if installed(&file) {
                file.canonicalize().unwrap_or(file)
            } else {
                file
            };
            if self.inside(&path) && Some(&path) != out.target.as_ref() {
                out.reads.push(path);
            }
        }
        if out.target.is_none() {
            self.probe_scope(dir, &mut ctx.missing_dependencies);
            out.candidates.extend(
                ctx.missing_dependencies
                    .into_iter()
                    .filter(|p| self.inside(p) && !p.exists()),
            );
        }
        out
    }

    fn probe_scope(&self, dir: &Path, missing: &mut impl Extend<PathBuf>) {
        for at in dir.ancestors().take_while(|p| p.starts_with(self.root)) {
            let file = at.join("package.json");
            if file.is_file() {
                break;
            }
            missing.extend([file]);
        }
    }

    fn pair(
        asked: &str,
        target: &Path,
        aliases: &[(String, Vec<String>)],
    ) -> Option<(PathBuf, PathBuf)> {
        let ext = Path::new(asked).extension()?.to_str()?;
        if !aliases
            .iter()
            .any(|(key, _)| key.strip_prefix('.') == Some(ext))
        {
            return None;
        }
        let twin = target.with_extension(ext);
        (twin != target && twin.is_file()).then(|| (twin, target.to_owned()))
    }
}

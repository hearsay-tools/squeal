use super::{Discovery, optional, resolve, text};
use squeal_json::{Value, object, to_string};
use squeal_keys::{digest::sha256_text, js::sort_utf16};
use std::{
    collections::HashMap,
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

pub(super) struct Files {
    pub cfg: Option<String>,
    pub site: Option<PathBuf>,
    pub entries: Vec<String>,
    pub pth: Vec<(String, String)>,
    pub urls: Vec<(String, String)>,
    pub entry_points: Vec<(String, String)>,
    interpreter: Value,
}
fn names(dir: &Path) -> io::Result<Vec<String>> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            return Ok(vec![]);
        }
        Err(e) => return Err(e),
    };
    let mut names = vec![];
    for entry in entries {
        names.push(entry?.file_name().to_string_lossy().into_owned());
    }
    sort_utf16(&mut names);
    Ok(names)
}

fn cfg_values(cfg: &Option<String>) -> HashMap<String, &str> {
    cfg.as_deref()
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim()))
        .collect()
}
fn minor(cfg: &HashMap<String, &str>) -> Option<String> {
    let (a, b) = cfg
        .get("version_info")
        .or_else(|| cfg.get("version"))?
        .split_once('.')?;
    let b = b.split(|c: char| !c.is_ascii_digit()).next()?;
    (!a.is_empty() && a.bytes().all(|c| c.is_ascii_digit()) && !b.is_empty())
        .then(|| format!("python{a}.{b}"))
}

fn site_packages(env: &Path, cfg: &Option<String>) -> io::Result<Option<PathBuf>> {
    let lib = env.join("lib");
    let mut dirs = names(&lib)?;
    if let Some(name) = minor(&cfg_values(cfg))
        && dirs.contains(&name)
    {
        dirs = vec![name];
    }
    let mut sites = dirs
        .into_iter()
        .map(|dir| lib.join(dir).join("site-packages"))
        .filter(|p| p.is_dir());
    let first = sites.next();
    Ok(if sites.next().is_none() { first } else { None })
}
impl Files {
    #[cfg(test)]
    pub(super) fn for_hash_test(entry: &str, cfg: Option<&str>) -> Self {
        Self {
            cfg: cfg.map(str::to_owned),
            site: None,
            entries: vec![entry.into()],
            pth: vec![],
            urls: vec![],
            entry_points: vec![],
            interpreter: Value::Null,
        }
    }

    pub fn read(d: &Discovery) -> io::Result<Self> {
        let cfg = optional(&d.env.join("pyvenv.cfg"))?;
        let site = site_packages(&d.env, &cfg)?;
        let mut entries = vec![];
        let mut pth = vec![];
        let mut urls = vec![];
        let mut entry_points = vec![];
        if let Some(site) = &site {
            for name in names(site)? {
                if name == "__pycache__" {
                    continue;
                }
                if name.ends_with(".pth") && !name.starts_with('.') {
                    pth.push((
                        name.clone(),
                        optional(&site.join(&name))?.unwrap_or_default(),
                    ));
                }
                if name.ends_with(".dist-info") {
                    let dist = site.join(&name);
                    if let Some(data) = optional(&dist.join("direct_url.json"))? {
                        urls.push((name.clone(), data));
                    }
                    if let Some(data) = optional(&dist.join("entry_points.txt"))? {
                        entry_points.push((name.clone(), data));
                    }
                }
                entries.push(name);
            }
        }
        let real = d
            .python
            .canonicalize()
            .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", d.python.display())))?;
        let m = fs::metadata(&real)?;
        let ns = |sec: i64, nsec: i64| i128::from(sec) * 1_000_000_000 + i128::from(nsec);
        let stat = format!(
            "{}:{}:{}:{}:{}",
            m.dev(),
            m.ino(),
            m.size(),
            ns(m.mtime(), m.mtime_nsec()),
            ns(m.ctime(), m.ctime_nsec())
        );
        let interpreter = object! {"realPath"=>text(&real),"stat"=>stat};
        Ok(Self {
            cfg,
            site,
            entries,
            pth,
            urls,
            entry_points,
            interpreter,
        })
    }
    // This local comparison proof is not the portable environment hash. Capture
    // the exact sources used for selection, not a second read after graphing.
    pub fn selection(&self) -> io::Result<(ImportRoots, Vec<Plugin>, String)> {
        let mut sources = Vec::new();
        let roots = self.roots(&mut sources)?;
        let plugins = self.plugins();
        let paths = roots.pth_paths.iter().map(|p| text(p)).collect::<Vec<_>>();
        let fingerprint = sha256_text(&to_string(&object! {
            "pyvenvCfg"=>self.cfg.as_deref(), "interpreter"=>self.interpreter.clone(),
            "site"=>self.site.as_deref().map(text), "siteEntries"=>&self.entries,
            "entryPoints"=>&self.entry_points,
            "pth"=>&self.pth, "directUrls"=>&self.urls, "paths"=>paths, "sources"=>sources
        }));
        Ok((roots, plugins, fingerprint))
    }

    fn roots(&self, sources: &mut Vec<(String, String)>) -> io::Result<ImportRoots> {
        let cfg = cfg_values(&self.cfg);
        let mut roots = ImportRoots {
            site_packages: self.site.clone(),
            system_site_packages: cfg
                .get("include-system-site-packages")
                .is_some_and(|s| s.eq_ignore_ascii_case("true")),
            ..Default::default()
        };
        if let (Some(home), Some(version)) = (cfg.get("home"), minor(&cfg))
            && Path::new(home).is_absolute()
        {
            let lib = resolve(Path::new(home), "../lib").join(version);
            roots.stdlib = vec![lib.clone(), lib.join("lib-dynload")];
        }
        if let Some(site) = &self.site {
            for (_, data) in &self.pth {
                for line in data.lines().map(str::trim_end) {
                    if line.starts_with('#') || line.is_empty() {
                        continue;
                    }
                    if line.starts_with("import ") || line.starts_with("import\t") {
                        let module = line[6..]
                            .trim_start()
                            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                            .next()
                            .unwrap();
                        if !module.is_empty()
                            && let Some(source) = optional(&site.join(format!("{module}.py")))?
                        {
                            sources.push((format!("{module}.py"), sha256_text(&source)));
                            finder(&source, &mut roots.mapped);
                        }
                    } else {
                        let path = resolve(site, line);
                        if path != *site && path.try_exists()? && !roots.pth_paths.contains(&path) {
                            roots.pth_paths.push(path);
                        }
                    }
                }
            }
        }
        Ok(roots)
    }
    fn plugins(&self) -> Vec<Plugin> {
        let mut plugins = vec![];
        for (dir, data) in &self.entry_points {
            let mut active = false;
            for line in data.lines().map(str::trim) {
                if line.starts_with('[') {
                    active = line == "[pytest11]";
                } else if active
                    && !line.starts_with(['#', ';'])
                    && let Some((name, value)) = line.split_once('=')
                {
                    let module = value.split(':').next().unwrap().trim();
                    if !module.is_empty() {
                        plugins.push(Plugin {
                            distribution: dir.split('-').next().unwrap().into(),
                            name: name.trim().into(),
                            module: module.into(),
                        });
                    }
                }
            }
        }
        plugins
    }
}

pub struct Plugin {
    pub distribution: String,
    pub name: String,
    pub module: String,
}
#[derive(Default)]
pub struct ImportRoots {
    pub stdlib: Vec<PathBuf>,
    pub site_packages: Option<PathBuf>,
    pub pth_paths: Vec<PathBuf>,
    pub mapped: Vec<MappedModule>,
    pub system_site_packages: bool,
}
pub struct MappedModule {
    pub module: String,
    pub path: PathBuf,
    pub finder: &'static str,
}

fn literal(s: &str) -> Option<(String, &str)> {
    let mut chars = s.trim_start().chars();
    let quote = chars.next()?;
    if !matches!(quote, '\'' | '"') {
        return None;
    }
    let mut value = String::new();
    while let Some(c) = chars.next() {
        if c == quote {
            return Some((value, chars.as_str().trim_start()));
        }
        value.push(if c == '\\' { chars.next()? } else { c });
    }
    None
}
fn finder(source: &str, out: &mut Vec<MappedModule>) {
    for line in source.lines() {
        if line.starts_with("MAPPING")
            && let Some((_, rhs)) = line.split_once('=')
            && let Some(mut pairs) = rhs.trim().strip_prefix('{')
        {
            while let Some((module, tail)) = literal(pairs) {
                let Some((path, tail)) = tail.strip_prefix(':').and_then(literal) else {
                    break;
                };
                out.push(MappedModule {
                    module,
                    path: path.into(),
                    finder: "setuptools",
                });
                let Some(next) = tail.strip_prefix(',') else {
                    break;
                };
                pairs = next;
            }
        }
        if let Some((_, args)) = line.split_once("map_module(")
            && let Some((module, tail)) = literal(args)
            && let Some((path, _)) = tail.strip_prefix(',').and_then(literal)
        {
            out.push(MappedModule {
                module,
                path: path.into(),
                finder: "editables",
            });
        }
    }
}

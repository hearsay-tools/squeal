//! One process project per container. Preserve graph evidence from the
//! bundled node:test and Jest adapters, including package and import edges.
use super::*;
use python::string;
use squeal_keys::packages::{PackageImport, RunnerPackages};
use squeal_wire::runner::{ModuleGlobs, Shared};

fn list<T>(v: &Value, f: impl Fn(&Value) -> io::Result<T>) -> io::Result<Vec<T>> {
    v.as_array()
        .ok_or_else(|| io::Error::other("missing container graph list"))?
        .iter()
        .map(f)
        .collect()
}
fn strings(v: &Value) -> io::Result<Vec<String>> {
    list(v, string)
}
fn flag(v: &Value, k: &str) -> io::Result<bool> {
    v.get(k)
        .map(|v| {
            v.as_bool()
                .ok_or_else(|| io::Error::other(format!("invalid {k}")))
        })
        .transpose()
        .map(Option::unwrap_or_default)
}
fn packages(v: &Value) -> io::Result<RunnerPackages> {
    let package = |p: &Value| {
        Ok(PackageImport {
            from: string(&p["from"])?,
            name: p["name"]
                .as_js_str()
                .ok_or_else(|| io::Error::other("invalid package name"))?
                .clone(),
            manifest: flag(p, "manifest")?,
        })
    };
    Ok(RunnerPackages {
        imports: list(&v["imports"], package)?,
        builtins: strings(&v["builtins"])?,
        runner: v
            .get("runner")
            .map(|r| list(r, package))
            .transpose()?
            .unwrap_or_default(),
    })
}
fn globs(v: &Value) -> io::Result<Vec<ModuleGlobs>> {
    list(v, |i| {
        Ok(ModuleGlobs {
            path: string(&i["path"])?,
            directories: strings(&i["directories"])?,
            recursive: strings(&i["recursive"])?,
        })
    })
}
pub(super) fn decode(
    frames: Vec<Value>,
    producer: Producer,
    kind: HostRunner,
) -> io::Result<Discovery> {
    let invalid = || io::Error::other("inconsistent container discovery replies");
    let [files, env, graph @ ..] = frames.as_slice() else {
        return Err(invalid());
    };
    let [env] = env.as_array().ok_or_else(invalid)?.as_slice() else {
        return Err(invalid());
    };
    let files = files.as_array().ok_or_else(invalid)?;
    if files.len() != graph.len()
        || env.get("core").is_some()
        || env["runnerName"] != kind.as_str()
        || env["runnerVersion"] == "unavailable"
    {
        return Err(invalid());
    }
    let shared = Shared::default();
    let imports = |v: &Value| shared.imports(v).map_err(io::Error::other);
    let environment = Environment {
        runner: RunnerEnvironment {
            project: string(&env["project"])?,
            runner_name: kind.as_str().into(),
            runner_version: string(&env["runnerVersion"])?,
            adapter_version: string(&env["adapterVersion"])?,
            resolved_config: string(&env["resolvedConfig"])?,
            files: strings(&env["files"])?,
        },
        root: env.get("root").map(string).transpose()?,
        observed_loads: flag(env, "observedLoads")?,
        filters_from: env.get("filtersFrom").map(string).transpose()?,
        optional_files: vec![], // only Vitest names some, and it has no container
        elsewhere: false,
        packages: env.get("packages").map(packages).transpose()?,
        imports: env.get("imports").map(imports).transpose()?,
        roots: env.get("roots").map(strings).transpose()?,
        walks: None,
    };
    let mut closures = Vec::new();
    for (file, c) in files.iter().zip(graph) {
        let test_file = TestFileRef::from_json(file).ok_or_else(invalid)?;
        if test_file.project != environment.runner.project
            || TestFileRef::from_json(&c["testFile"]).as_ref() != Some(&test_file)
        {
            return Err(invalid());
        }
        closures.push(Closure {
            test_file,
            paths: shared.names(strings(&c["paths"])?.iter().map(String::as_str)),
            packages: c.get("packages").map(packages).transpose()?,
            imports: c.get("imports").map(imports).transpose()?,
            globs: c.get("globs").map(globs).transpose()?,
            own_walk: true,
        });
    }
    Ok(Discovery {
        remark: None,
        admission: None,
        incomplete: HashMap::new(),
        producer,
        environment,
        closures,
    })
}

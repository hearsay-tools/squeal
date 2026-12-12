//! `test/contracts/keys/corpus-vectors.ts`: compare the intermediate
//! fingerprints, the dependency segment and the two final keys together.
use super::core::{environments, test_file};
use super::input::{Table, pairs, text, texts};
use super::tree::Tree;
use squeal_json::{Value, object};
use squeal_keys::check_key::check_key;
use squeal_keys::environment::{KEY_FORMAT_VERSION, environment_hash};
use squeal_keys::packages::{PackageImport, RunnerPackages, installed_dependencies};

pub(super) fn imports(value: &Value) -> Vec<PackageImport> {
    value
        .as_array()
        .expect("array of imports")
        .iter()
        .map(|entry| PackageImport {
            from: text(entry, "from").to_owned(),
            name: entry["name"].as_js_str().expect("package name").clone(),
            manifest: entry
                .get("manifest")
                .is_some_and(|v| v.as_bool().expect("manifest flag")),
        })
        .collect()
}

fn packages(value: Option<&Value>) -> Option<RunnerPackages> {
    value.map(|v| RunnerPackages {
        imports: imports(&v["imports"]),
        builtins: texts(&v["builtins"]),
        runner: v.get("runner").map(imports).unwrap_or_default(),
    })
}

pub fn reproduce(input: &Value) -> Value {
    let (mut core, runner) = environments(input);
    let mut dependencies = input
        .get("dependencies")
        .map_or("", |v| v.as_str().unwrap())
        .to_owned();
    let mut installed = Value::Null;
    if let Some(files) = input.get("installed") {
        let mut tree = Tree::default();
        for (path, data) in pairs(files) {
            tree.file(&path, data);
        }
        let read = installed_dependencies(&tree, "").unwrap();
        installed = object! { "fingerprint" => &read.fingerprint, "note" => read.note.clone(), "patches" => &read.patches };
        if let Some(p) = input.get("packages") {
            let mut keys = read.dependency_keys(packages(p.get("environment")).as_ref());
            dependencies = keys.of(packages(p.get("testFile")).as_ref());
            core.installed_dependencies = keys.environment;
        } else {
            core.installed_dependencies = read.fingerprint;
        }
    }
    let table = Table::of(&input["hashes"]);
    let env =
        environment_hash(&core, &runner, |p| Some(table.hash(p)), KEY_FORMAT_VERSION).unwrap();
    let check = check_key(
        &env,
        test_file(&input["testFile"]),
        &texts(&input["closure"]),
        |p| table.hash(p),
        &dependencies,
    );
    object! {"installed" => installed, "environmentInstalled" => core.installed_dependencies,
    "dependencies" => dependencies, "keys" => object! { "env" => env, "check" => check }}
}

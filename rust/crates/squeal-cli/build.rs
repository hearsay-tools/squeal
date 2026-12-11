//! Spec 032 D1: the binary's version is the repository's `package.json` version, read at build
//! time, so `squeal --version` agrees with TypeScript without a second version field.

use std::fs;

use squeal_json::Value;

const PACKAGE_JSON: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../package.json");

fn main() {
    println!("cargo::rerun-if-changed={PACKAGE_JSON}");
    let text =
        fs::read_to_string(PACKAGE_JSON).unwrap_or_else(|error| panic!("{PACKAGE_JSON}: {error}"));
    let package =
        squeal_json::parse(&text).unwrap_or_else(|error| panic!("{PACKAGE_JSON}: {error}"));
    let Value::Object(package) = package else {
        panic!("{PACKAGE_JSON}: not a JSON object");
    };
    let Some(Value::String(version)) = package.get("version") else {
        panic!("{PACKAGE_JSON}: no string \"version\"");
    };
    println!("cargo::rustc-env=SQUEAL_VERSION={version}");
}

//! Tiny independent schema-1 fixture for tampering, including Rust-only CI.
use super::*;
use sha2::{Digest, Sha256};
use squeal_json::{Value, object, to_string_pretty};
use std::path::PathBuf;

pub fn hash(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
pub fn checksum(h: &mut [u8]) {
    h[148..156].fill(b' ');
    let sum: u32 = h[..512].iter().map(|&b| u32::from(b)).sum();
    h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
}
fn entry(path: &str, body: &[u8], mode: i64) -> Vec<u8> {
    let mut h = vec![0; 512];
    h[..path.len()].copy_from_slice(path.as_bytes());
    h[100..107].copy_from_slice(format!("{mode:07o}").as_bytes());
    h[108..115].fill(b'0');
    h[116..123].fill(b'0');
    h[124..135].copy_from_slice(format!("{:011o}", body.len()).as_bytes());
    h[136..147].fill(b'0');
    h[156] = b'0';
    h[257..262].copy_from_slice(b"ustar");
    h[263..265].fill(b'0');
    checksum(&mut h);
    h.extend_from_slice(body);
    h.resize(h.len().next_multiple_of(512), 0);
    h
}
pub fn write(home: &Path, binary: &[u8], version: &str) -> (PathBuf, PathBuf) {
    let (platform, target) = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => ("linux-x64", "x86_64-unknown-linux-musl"),
        ("linux", "aarch64") => ("linux-arm64", "aarch64-unknown-linux-musl"),
        ("macos", "aarch64") => ("darwin-arm64", "aarch64-apple-darwin"),
        ("macos", "x86_64") => ("darwin-x64", "x86_64-apple-darwin"),
        _ => panic!(),
    };
    let commit = "a".repeat(40);
    let mut files = vec![];
    let mut entries = std::collections::BTreeMap::new();
    for path in include_str!("../../src/update/inventory.txt").lines() {
        if path == "bundle.json" {
            continue;
        }
        let (body, mode) = if path == "bin/squeal" {
            (binary, 0o755)
        } else {
            (path.as_bytes(), 0o644)
        };
        files.push(
            object! {"path"=>path,"sha256"=>hash(body),"size"=>body.len() as i64,"mode"=>mode},
        );
        entries.insert(path, entry(path, body, mode));
    }
    let manifest = object! {"schemaVersion"=>1,"version"=>version,"platform"=>platform,"target"=>target,"commit"=>&commit,"files"=>files};
    let text = format!("{}\n", to_string_pretty(&manifest));
    entries.insert("bundle.json", entry("bundle.json", text.as_bytes(), 0o644));
    let mut tar = entries.into_values().flatten().collect::<Vec<_>>();
    tar.extend([0; 1024]);
    let archive = squeal_ci::codec::gzip(&tar);
    let asset = format!("squeal-{platform}.tar.gz");
    let desc: Value = object! {"schemaVersion"=>1,"version"=>version,"tag"=>format!("squeal--v{version}"),"platform"=>platform,"target"=>target,"commit"=>commit,"asset"=>&asset,"size"=>archive.len() as i64,"sha256"=>hash(&archive),"binarySize"=>binary.len() as i64,"binarySha256"=>hash(binary)};
    let dir = home.join("assets");
    fs::create_dir_all(&dir).unwrap();
    let metadata = dir.join(format!("squeal-{platform}.sha256.json"));
    fs::write(&metadata, to_string_pretty(&desc)).unwrap();
    fs::write(dir.join(&asset), archive).unwrap();
    (dir.join(asset), metadata)
}

pub fn script(version: &str, body: &str) -> String {
    format!("#!/bin/sh\nif [ \"$1\" = --version ]; then echo '{version}'; exit 0; fi\n{body}\n")
}

pub fn release(home: &Path, version: &str) -> (PathBuf, PathBuf) {
    write(home, script(version, "echo native").as_bytes(), version)
}

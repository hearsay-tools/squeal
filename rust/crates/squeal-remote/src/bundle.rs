//! 021 D14: check, stage, verify and publish the local CLI's runtime directories.
use crate::{
    provider::{RemotePlaces, SshTarget},
    ssh::{RunOptions, quoted_prefix, shell_quote, ssh_failure, ssh_run},
    tar::{TarFile, tar_of},
};
use sha2::{Digest, Sha256};
use squeal_json::{JsString, parse};
use squeal_worktree::WorktreeEnv;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone)]
pub struct Bundle {
    pub root: PathBuf,
    pub files: Vec<String>,
    pub cli: String,
    pub checksum: String,
}

pub fn read_bundle(cli: &Path) -> Option<Bundle> {
    if !cli.as_os_str().as_encoded_bytes().ends_with(b".mjs") {
        return None;
    }
    let parent = cli.parent()?;
    let root = parent.parent()?;
    let mut files = vec![];
    walk(root, "", &mut files).ok()?;
    squeal_keys::js::sort_utf16(&mut files);
    let cli = format!(
        "{}/{}",
        parent.file_name()?.to_str()?,
        cli.file_name()?.to_str()?
    );
    if !files.contains(&cli) {
        return None;
    }
    let checksum = checksum_of(root, &files).ok()?;
    Some(Bundle {
        root: root.into(),
        files,
        cli,
        checksum,
    })
}
fn walk(root: &Path, rel: &str, files: &mut Vec<String>) -> io::Result<()> {
    for entry in fs::read_dir(root.join(rel))? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if !kind.is_dir() && (!kind.is_file() || rel.is_empty()) {
            continue;
        }
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| io::Error::other("bundle path not UTF-8"))?;
        let path = if rel.is_empty() {
            name
        } else {
            format!("{rel}/{name}")
        };
        if kind.is_dir() {
            walk(root, &path, files)?
        } else {
            files.push(path)
        }
    }
    Ok(())
}
pub fn checksum_of(root: &Path, files: &[String]) -> io::Result<String> {
    let mut h = Sha256::new();
    for path in files {
        let bytes = fs::read(root.join(path))?;
        h.update(format!("{path}\n{}\n", bytes.len()));
        h.update(bytes);
    }
    Ok(squeal_keys::digest::hex(&h.finalize()))
}

pub fn bundle_dir(places: &RemotePlaces, version: &str) -> String {
    format!("{}/squeal/{version}", places.cache)
}

pub const CHECK_SCRIPT: &str = concat!(
    r#"const fs=require("fs"),path=require("path"),crypto=require("crypto");"#,
    r#"const [,mode,dir,want]=process.argv;const files=[];"#,
    r#"const walk=(d,r)=>{for(const e of fs.readdirSync(d,{withFileTypes:true})){const p=r===""?e.name:r+"/"+e.name;"#,
    r#"if(e.isDirectory())walk(path.join(d,e.name),p);else if(e.isFile())files.push(p);}};"#,
    r#"let got="absent";try{walk(dir,"");files.sort();const h=crypto.createHash("sha256");"#,
    r#"for(const f of files){const b=fs.readFileSync(path.join(dir,f));h.update(f+"\n"+b.length+"\n");h.update(b);}"#,
    r#"got=h.digest("hex");}catch{}"#,
    r#"const bundle=got===want?"present":got==="absent"?"absent":"differs";"#,
    r#"if(mode==="verify")process.exit(bundle==="present"?0:1);"#,
    r#"let git=null;try{git=require("child_process").execFileSync("git",["--version"],{encoding:"utf8",stdio:["ignore","pipe","ignore"]}).trim();}catch{}"#,
    r#"process.stdout.write(JSON.stringify({node:process.version,platform:process.platform,arch:process.arch,bundle,git}));"#,
);

/// Another start can put its copy there after the look for one. Then `mv`
/// fails, or moves this copy into that one. This only fails.
const RENAME_SCRIPT: &str = r#"const [,from,to]=process.argv;try{require("fs").renameSync(from,to);}catch(e){console.error(e.message);process.exit(1);}"#;

#[derive(Debug, Clone)]
pub struct RemoteCheck {
    pub node: JsString,
    pub platform: Option<JsString>,
    pub arch: Option<JsString>,
    pub bundle: JsString,
    /// Not reported, reported missing, or the Git version text.
    pub git: Option<Option<JsString>>,
}
#[derive(Debug, Clone)]
pub struct Ensured {
    pub check: RemoteCheck,
    pub copied: bool,
}

fn parse_check(stdout: &str) -> Option<RemoteCheck> {
    let data = parse(stdout).ok()?;
    let field = |k: &str| data[k].as_js_str().cloned();
    Some(RemoteCheck {
        node: field("node")?,
        platform: field("platform"),
        arch: field("arch"),
        bundle: field("bundle")?,
        git: data.get("git").map(|_| field("git")),
    })
}

pub fn ensure_bundle(
    env: &WorktreeEnv,
    target: &SshTarget,
    places: &RemotePlaces,
    version: &str,
    bundle: &Bundle,
    limit: RunOptions<'_>,
) -> Result<Ensured, String> {
    let dir = bundle_dir(places, version);
    let q = shell_quote(&dir);
    let node = shell_quote(&places.node);
    let script = shell_quote(CHECK_SCRIPT);
    let checksum = shell_quote(&bundle.checksum);
    let check_cmd = format!("{node} -e {script} check {q} {checksum}");
    let result = ssh_run(env, target, &check_cmd, limit);
    let what = format!("could not check Squeal on {}", target.destination);
    if result.code != Some(0) {
        return Err(ssh_failure(&what, &result));
    }
    let check = parse_check(&result.stdout).ok_or_else(|| {
        format!(
            "{what}: its Node printed {}",
            quoted_prefix(&result.stdout, 200)
        )
    })?;
    if check.bundle == "present" {
        return Ok(Ensured {
            check,
            copied: false,
        });
    }
    let rename = shell_quote(RENAME_SCRIPT);
    let copy = format!(
        r#"set -e
t={q}.part.$$
rm -rf "$t"
mkdir -p "$t"
tar -xf - -C "$t"
{node} -e {script} verify "$t" {checksum}
{node} -e {script} verify {q} {checksum} || {{
rm -rf {q}.old.$$
if [ -e {q} ]; then mv {q} {q}.old.$$ || :; fi
{node} -e {rename} "$t" {q} || {node} -e {script} verify {q} {checksum}
}}
rm -rf "$t" {q}.old.$$"#
    );
    let contents = bundle
        .files
        .iter()
        .map(|path| fs::read(bundle.root.join(path)).map_err(|e| format!("bundle: {path}: {e}")))
        .collect::<Result<Vec<_>, _>>()?;
    let files = bundle
        .files
        .iter()
        .zip(&contents)
        .map(|(path, bytes)| TarFile { path, bytes })
        .collect::<Vec<_>>();
    let archive = tar_of(&files)?;
    let copied = ssh_run(
        env,
        target,
        &format!("sh -c {}", shell_quote(&copy)),
        RunOptions {
            input: &archive,
            ..limit
        },
    );
    if copied.code != Some(0) {
        return Err(ssh_failure(
            &format!("could not copy Squeal to {}:{dir}", target.destination),
            &copied,
        ));
    }
    Ok(Ensured {
        check,
        copied: true,
    })
}

mod channel;
mod deleted;
mod ending;
mod fixture;
mod launchers;
mod live;
mod loaded;
mod refusal;
mod removed;
mod rollback;
mod tamper;
use std::{fs, path::Path, process::Command};

const BIN: &str = env!("CARGO_BIN_EXE_squeal");

fn isolated(home: &Path, binary: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut cmd = Command::new(binary);
    cmd.current_dir(home)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap())
        .env("HOME", home)
        .env("GIT_NO_REPLACE_OBJECTS", "1");
    for (name, dir) in [
        ("TMPDIR", "tmp"),
        ("XDG_DATA_HOME", "data"),
        ("XDG_CONFIG_HOME", ".config"),
        ("XDG_STATE_HOME", "state"),
        ("XDG_CACHE_HOME", "cache"),
        ("XDG_RUNTIME_DIR", "run"),
        ("CODEX_HOME", "codex"),
        ("CLAUDE_CONFIG_DIR", "claude"),
        ("SQUEAL_BIN_DIR", "bin"),
        ("SQUEAL_NATIVE_HOME", "native"),
        ("SQUEAL_RELEASE_SOURCE", "assets"),
    ] {
        cmd.env(name, home.join(dir));
    }
    cmd
}

#[test]
fn options_and_read_only_check() {
    let tmp = tempfile::tempdir().unwrap();
    let run = |flags: &[&str]| {
        isolated(tmp.path(), BIN)
            .arg("update")
            .args(flags)
            .output()
            .unwrap()
    };
    for flag in ["-h", "--help"] {
        let out = run(&[flag]);
        assert!(
            out.status.success() && String::from_utf8_lossy(&out.stdout).contains("--rollback"),
            "{out:?}"
        );
    }
    for flag in ["--force", "--version", "--source"] {
        let out = run(&[flag]);
        assert_eq!(out.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&out.stderr).contains("usage: squeal update"));
    }
    let out = run(&["--check", "--version", "0.2.0-beta.1"]);
    assert!(out.status.success(), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stdout).contains("0.2.0-beta.1"));
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0);
}

fn ok(cmd: &mut Command) -> String {
    let out = cmd.output().unwrap();
    assert!(out.status.success(), "{:?}: {out:?}", cmd.get_args());
    String::from_utf8(out.stdout).unwrap()
}

fn temp() -> tempfile::TempDir {
    let tmp = tempfile::tempdir_in(fs::canonicalize("/tmp").unwrap()).unwrap();
    for name in ["run", "tmp", "bin"] {
        fs::create_dir(tmp.path().join(name)).unwrap();
    }
    tmp
}

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .unwrap()
}
fn pack(home: &Path, binary: &Path, version: &str) {
    if !has_packer() {
        fixture::write(home, &fs::read(binary).unwrap(), version);
        return;
    }
    let target = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "x86_64-unknown-linux-musl",
        ("linux", "aarch64") => "aarch64-unknown-linux-musl",
        ("macos", "aarch64") => "aarch64-apple-darwin",
        ("macos", "x86_64") => "x86_64-apple-darwin",
        _ => panic!(),
    };
    ok(isolated(home, root().join("node_modules/.bin/tsx"))
        .current_dir(root())
        .args([
            "scripts/package-rust-bundle.ts",
            "--target",
            target,
            "--version",
            version,
            "--binary",
        ])
        .arg(binary)
        .arg("--out")
        .arg(home.join("assets")));
}

#[test]
fn beta_install_and_restore() {
    let tmp = temp();
    let home = tmp.path();
    let binary = home.join("squeal");
    fs::write(&binary, fixture::script("0.2.0-beta.1", "echo beta")).unwrap();
    pack(home, &binary, "0.2.0-beta.1");
    let launcher = home.join("bin/squeal");
    fs::write(
        &launcher,
        "#!/bin/sh\n# squeal-launcher format 10\necho old\n",
    )
    .unwrap();
    ok(isolated(home, BIN).args([
        "update",
        "--version",
        "squeal--v0.2.0-beta.1",
        "--prerelease",
        "--yes",
    ]));
    assert_eq!(ok(isolated(home, &launcher).env("PATH", "")), "beta\n");
    assert!(home.join("native/previous.json").is_file());
    let repeat = || ok(isolated(home, BIN).args(["update", "--version", "0.2.0-beta.1", "--yes"]));
    assert!(repeat().contains("up to date"));
    let tree = home.join("native/versions/0.2.0-beta.1");
    fs::rename(&tree, home.join("aside")).unwrap();
    assert!(!repeat().contains("up to date"));
    assert_eq!(ok(isolated(home, &launcher).env("PATH", "")), "beta\n");
    ok(isolated(home, BIN).args(["update", "--rollback", "--yes"]));
    assert_eq!(
        fs::read_to_string(&launcher).unwrap(),
        "#!/bin/sh\n# squeal-launcher format 10\necho old\n"
    );
    assert!(!home.join("native/current").is_symlink());
}

// Rust-only CI doesn't install the TypeScript build toolchain. The real
// cross-runtime proofs require the repo's pnpm install and both runtimes:
// rust.yml's installer job. Elsewhere each names itself in the file of
// SQUEAL_TESTS_NOT_RUN, since a test that returns early counts as passed.
fn has_packer() -> bool {
    present("packer", root().join("node_modules/.bin/tsx").is_file())
}

fn present(what: &str, found: bool) -> bool {
    use std::io::Write;
    if !found && let Some(list) = std::env::var_os("SQUEAL_TESTS_NOT_RUN") {
        let test = std::thread::current();
        let line = format!("no {what}: {}\n", test.name().unwrap_or("?"));
        let mut file = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(list)
            .unwrap();
        file.write_all(line.as_bytes()).unwrap();
    }
    found
}

mod harness;
mod stopped;
mod switch;
mod writers;

#[test]
fn prerelease_fetches_only_the_two_pinned_assets() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = temp();
    let home = tmp.path();
    let (archive, descriptor) = fixture::release(home, "0.2.0-beta.263");
    let curl = home.join("bin/curl");
    fs::write(
        &curl,
        r#"#!/bin/sh
for url do :; done
printf '%s\n' "$url" >> "$HOME/urls"
exec cat "$HOME/assets/${url##*/}"
"#,
    )
    .unwrap();
    fs::set_permissions(curl, fs::Permissions::from_mode(0o755)).unwrap();
    let path = std::env::join_paths(
        std::iter::once(home.join("bin"))
            .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();
    for args in [
        vec!["--prerelease"],
        vec!["--version", "0.2.0-beta.263"],
        vec!["--version", "squeal--v0.2.0-beta.263", "--prerelease"],
    ] {
        fs::write(home.join("urls"), "").unwrap();
        ok(isolated(home, BIN)
            .env_remove("SQUEAL_RELEASE_SOURCE")
            .env("PATH", &path)
            .args(["update", "--yes"])
            .args(args));
        let urls = fs::read_to_string(home.join("urls")).unwrap();
        let prefix =
            "https://github.com/hearsay-tools/squeal/releases/download/squeal--v0.2.0-beta.263";
        let expected = [&descriptor, &archive]
            .map(|p| format!("{prefix}/{}\n", p.file_name().unwrap().to_str().unwrap()))
            .concat();
        assert_eq!(urls, expected);
    }
}

#[test]
fn prerelease_is_pinned_even_on_a_mirror() {
    let tmp = temp();
    let home = tmp.path();
    fixture::release(home, "0.2.0-beta.999");
    for flags in [&["--source", "assets"][..], &[]] {
        let out = isolated(home, BIN)
            .args(["update", "--prerelease", "--yes"])
            .args(flags)
            .output()
            .unwrap();
        assert!(!out.status.success(), "{out:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("channel or version mismatch"));
        assert!(!home.join("native").exists());
    }
    ok(isolated(home, BIN).args([
        "update",
        "--yes",
        "--version",
        "0.2.0-beta.999",
        "--source",
        "assets",
    ]));
    assert_eq!(
        home.join("native/current").read_link().unwrap(),
        Path::new("versions/0.2.0-beta.999")
    );
}

//! Q2: fail individual reads on real pnpm trees, even as root in CI.
use super::*;
use rustix::io::Errno;
use squeal_keys::packages::{PackageImport, RunnerPackages, installed_dependencies};
use std::{fs, path::PathBuf};

const STORE: &str = "node_modules/.pnpm";
const SCOPE: &str = "node_modules/@scope";
const UNLISTED: &str = "node_modules/@scope/hidden";

struct Pnpm(PathBuf);

impl Pnpm {
    fn new(name: &str) -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../target/q2-{name}-{}", std::process::id()));
        fs::create_dir_all(root.parent().unwrap()).unwrap();
        fs::create_dir(&root).unwrap();
        fs::create_dir_all(root.join(STORE)).unwrap();
        fs::write(
            root.join("node_modules/.modules.yaml"),
            r#"{"nodeLinker":"isolated","virtualStoreDir":".pnpm"}"#,
        )
        .unwrap();
        fs::write(
            root.join("node_modules/.pnpm/lock.yaml"),
            "lockfileVersion: '9.0'\nimporters:\n  .: {}\n",
        )
        .unwrap();
        Self(root)
    }

    fn source(&self, fault: Option<(&'static str, Errno)>) -> DiskInstall {
        let mut disk = DiskInstall::new(&self.0).unwrap();
        disk.fault = fault;
        disk
    }
}

impl Drop for Pnpm {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn assert_failure(disk: DiskInstall, path: &str, cause: Errno) {
    let error = disk
        .finish()
        .expect_err("certified an incomplete observation");
    let expected = io::Error::from(cause);
    assert_eq!(error.kind(), expected.kind());
    assert!(error.to_string().contains(path), "{error}");
    assert!(error.to_string().contains(&expected.to_string()), "{error}");
}

#[test]
fn denied_scope_can_have_the_same_digest_as_empty_but_not_the_same_verdict() {
    let t = Pnpm::new("scope");
    fs::create_dir(t.0.join(SCOPE)).unwrap();
    let empty = t.source(None);
    let fingerprint = installed_dependencies(&empty, "").unwrap().fingerprint;
    empty.finish().unwrap();

    fs::create_dir(t.0.join(UNLISTED)).unwrap();
    let disk = t.source(Some((SCOPE, Errno::ACCESS)));
    let deps = installed_dependencies(&disk, "").unwrap();
    assert_eq!(deps.note, None);
    assert_eq!(deps.fingerprint, fingerprint);
    drop(deps);
    assert_failure(disk, SCOPE, Errno::ACCESS);

    let retry = t.source(None);
    let note = installed_dependencies(&retry, "").unwrap().note.unwrap();
    assert!(note.as_str().unwrap().contains(UNLISTED));
    retry.finish().unwrap(); // Optional nested node_modules directories are absent.
}

#[test]
fn stale_fallback_does_not_hide_virtual_store_io_failure() {
    let t = Pnpm::new("store");
    fs::create_dir_all(t.0.join(UNLISTED)).unwrap();
    let nested = t.0.join("node_modules/.pnpm/p@1/node_modules/p");
    fs::create_dir_all(&nested).unwrap();
    fs::write(nested.join("package.json"), r#"{"name":"p","version":"1"}"#).unwrap();
    let disk = t.source(Some((STORE, Errno::IO)));
    let partial = installed_dependencies(&disk, "").unwrap();
    assert!(partial.note.is_some());
    let fingerprint = partial.fingerprint.clone();
    drop(partial);
    assert_failure(disk, STORE, Errno::IO);

    let retry = t.source(None);
    assert_ne!(
        installed_dependencies(&retry, "").unwrap().fingerprint,
        fingerprint
    );
    retry.finish().unwrap();
}

#[test]
fn a_late_scan_fault_stays_opaque_and_invalidates_the_observation() {
    let t = Pnpm::new("lazy");
    let folder = "node_modules/p";
    fs::create_dir(t.0.join(folder)).unwrap();
    fs::write(
        t.0.join("node_modules/.package-lock.json"),
        r#"{"packages":{"node_modules/p":{"version":"1"}}}"#,
    )
    .unwrap();
    let disk = t.source(Some((folder, Errno::ACCESS)));
    let mut keys = installed_dependencies(&disk, "")
        .unwrap()
        .dependency_keys(Some(&RunnerPackages::default()));
    assert!(disk.failure.get().is_none());
    let imports = RunnerPackages {
        imports: vec![PackageImport {
            from: String::new(),
            name: "p".into(),
            manifest: false,
        }],
        ..Default::default()
    };
    assert_eq!(keys.of(Some(&imports)), format!("whole:{}", keys.installed));
    drop(keys);
    assert_failure(disk, folder, Errno::ACCESS);
}

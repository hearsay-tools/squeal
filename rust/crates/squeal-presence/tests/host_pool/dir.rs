//! `PoolDir::prepare` as `preparePrivateDir(dir, uid, "capacity pool directory")`.

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};

use squeal_presence::host::pool::{PoolDir, PoolError};

use crate::common::{TempDir, owner, uid, wall_ms};

fn mode(path: &std::path::Path) -> u32 {
    fs::symlink_metadata(path).unwrap().permissions().mode() & 0o777
}

fn refusal(result: Result<PoolDir, PoolError>) -> String {
    match result {
        Err(PoolError::Refused(text)) => text,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn prepare_makes_a_missing_directory_and_its_parents_private() {
    let base = TempDir::new("dir-new");
    let dir = base.0.join("run/user/squeal");
    let pool = PoolDir::prepare(&dir, uid()).unwrap();
    assert_eq!(pool.path(), dir);
    for made in ["run", "run/user", "run/user/squeal"] {
        assert_eq!(mode(&base.0.join(made)), 0o700, "{made}");
    }
    // Prepared again, as each acquire does: unchanged.
    assert_eq!(PoolDir::prepare(&dir, uid()).unwrap(), pool);
}

#[test]
fn prepare_repairs_a_directory_of_its_own_readable_by_others() {
    let base = TempDir::new("dir-repair");
    let dir = base.0.join("squeal");
    fs::create_dir(&dir).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
    PoolDir::prepare(&dir, uid()).unwrap();
    assert_eq!(mode(&dir), 0o700);
}

#[test]
fn prepare_refuses_a_directory_others_could_write_in() {
    let base = TempDir::new("dir-world");
    let dir = base.0.join("squeal");
    fs::create_dir(&dir).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o777)).unwrap();
    let text = refusal(PoolDir::prepare(&dir, uid()));
    assert_eq!(
        text,
        format!(
            "capacity pool directory {} has mode 777, not 700; refusing to use it",
            dir.display()
        )
    );
    assert_eq!(mode(&dir), 0o777, "not repaired");
}

#[test]
fn prepare_refuses_another_users_directory() {
    let base = TempDir::new("dir-owner");
    let dir = base.0.join("squeal");
    fs::create_dir(&dir).unwrap();
    let text = refusal(PoolDir::prepare(&dir, uid() + 1));
    assert!(text.contains(&format!("is owned by uid {}, not {}", uid(), uid() + 1)));
}

#[test]
fn prepare_refuses_a_link_or_a_file_in_the_pools_place() {
    let base = TempDir::new("dir-link");
    let target = base.0.join("elsewhere");
    fs::create_dir(&target).unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o750)).unwrap();
    let link = base.0.join("squeal");
    symlink(&target, &link).unwrap();
    let text = refusal(PoolDir::prepare(&link, uid()));
    assert!(
        text.ends_with("is not a directory; refusing to use it"),
        "{text}"
    );
    assert_eq!(mode(&target), 0o750, "the link's target is not repaired");

    let file = base.0.join("file");
    fs::write(&file, "").unwrap();
    let text = refusal(PoolDir::prepare(&file, uid()));
    assert!(
        text.ends_with("is not a directory; refusing to use it"),
        "{text}"
    );
}

#[test]
fn prepare_resolves_a_linked_parent_so_permits_open_without_links() {
    let base = TempDir::new("dir-alias");
    fs::create_dir(base.0.join("real")).unwrap();
    symlink(base.0.join("real"), base.0.join("alias")).unwrap();
    let pool = PoolDir::prepare(&base.0.join("alias/squeal"), uid()).unwrap();
    assert_eq!(pool.path(), base.0.join("real/squeal"));
    // `SQLITE_OPEN_NOFOLLOW` would refuse the alias; the resolved path takes.
    assert!(pool.take(0, &owner("wt"), &wall_ms).unwrap().is_some());
}

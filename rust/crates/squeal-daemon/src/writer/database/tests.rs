use super::*;
use std::os::unix::fs::PermissionsExt;

fn fixture() -> (tempfile::TempDir, Scratch, Connection) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    crate::common::git(&root, &["init", "-q"]);
    let scratch = Scratch::initialize(&root).unwrap();
    let db = Database::new(&scratch, StoreKind::Main)
        .unwrap()
        .writer(true)
        .unwrap();
    (tmp, scratch, db)
}

#[test]
fn snapshot_always_checks_live_schema_and_pragmas() -> io::Result<()> {
    let (_tmp, scratch, main) = fixture();
    for kind in StoreKind::ALL {
        let db = if kind == StoreKind::Main {
            None
        } else {
            Some(Database::new(&scratch, kind)?.writer(true)?)
        };
        let db = db.as_ref().unwrap_or(&main);
        let check = || snapshot(&scratch, kind, |_| Ok(()));
        check()?;
        db.execute_batch("PRAGMA user_version=9").unwrap();
        assert_eq!(check().unwrap_err().kind(), io::ErrorKind::InvalidData);
        db.execute_batch("PRAGMA user_version=1; CREATE TABLE unexpected(id)")
            .unwrap();
        assert_eq!(check().unwrap_err().kind(), io::ErrorKind::InvalidData);
        db.execute_batch("DROP TABLE unexpected").unwrap();
        check()?;
    }
    Ok(())
}

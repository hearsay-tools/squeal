use super::*;
use squeal_store::repos::KEY_REVISION;

type Rows = Vec<Vec<Sql>>;
type Snapshot = std::collections::BTreeMap<&'static str, Rows>;

fn rows(db: &Connection, sql: &str) -> Rows {
    let mut query = db.prepare(sql).unwrap();
    let n = query.column_count();
    query
        .query_map([], |r| (0..n).map(|i| r.get(i)).collect())
        .unwrap()
        .collect::<Result<_>>()
        .unwrap()
}

pub(super) fn snapshot(db: &Connection) -> Snapshot {
    [
        "test_file_keys",
        "test_files",
        "test_file_list_walks",
        "test_file_list_package_views",
        "test_file_imports",
        "file_hashes",
        "meta",
        "known_states",
        "checks",
    ]
    .map(|table| {
        (
            table,
            rows(
                db,
                &if table == "test_file_keys" {
                    // As each reader has it: a listing leaves the rows it does not change.
                    let revision = KEY_REVISION.replace("?1", &format!("'{ROOT}'"));
                    format!(
                        "SELECT worktree_id,project,path,key,{revision},pending
                         FROM test_file_keys k ORDER BY 1,2,3"
                    )
                } else {
                    format!("SELECT * FROM {table} ORDER BY 1,2")
                },
            ),
        )
    })
    .into()
}

pub(super) fn committed(
    db: &mut Connection,
    inv: &Inventory,
    before: &Snapshot,
    names: &[Vec<u8>],
) {
    let mut files: Vec<_> = inv.files.iter().collect();
    files.sort_by_key(|(f, _)| &f.path);
    let after = snapshot(db);
    for table in [
        "test_file_keys",
        "test_files",
        "test_file_list_walks",
        "test_file_imports",
    ] {
        assert_eq!(after[table].len(), files.len());
    }
    for (i, (f, row)) in files.into_iter().enumerate() {
        let text = |s: &str| Sql::Text(s.into());
        let path = text(&f.path);
        let key = text(row.key.as_ref().unwrap());
        let walk = row.walk.as_ref().unwrap();
        // The first file has another key each time. What the others share stays.
        let at = Sql::Integer(if i == 0 { inv.at } else { 100 });
        assert_eq!(
            after["test_file_keys"][i],
            [
                text(ROOT),
                text("app"),
                path.clone(),
                key.clone(),
                inv.revision.into(),
                Sql::Null
            ]
        );
        assert_eq!(
            after["test_files"][i],
            [
                text("app"),
                path.clone(),
                text(&row.paths.text()),
                0.into(),
                text("static imports plus declared inputs"),
                at.clone(),
                text(ROOT)
            ]
        );
        assert_eq!(
            after["test_file_list_walks"][i],
            [
                text("app"),
                path.clone(),
                key.clone(),
                text(&walk.hash),
                at.clone(),
                text(ROOT),
                at
            ]
        );
        assert_eq!(
            after["test_file_imports"][i],
            [
                text("app"),
                path,
                key,
                text("env"),
                Sql::Blob(walk.bytes.clone()),
                if i == 0 { inv.at.into() } else { 100.into() }
            ]
        );
    }
    assert!(after["test_file_list_package_views"].is_empty());
    assert!(after["file_hashes"] == before["file_hashes"]);
    let mut meta = before["meta"].clone();
    if inv.revision == 1 {
        meta.push(vec![
            Sql::Text(format!("runners:{ROOT}")),
            Sql::Text(r#"[{"project":"app","runner":"vitest"}]"#.into()),
        ]);
    }
    // A real ledger seal must prove the full set against the stored rows and
    // its fresh nonce, including the 1-file edit on the second revision.
    let saved = ledger::load(&db.transaction().unwrap(), ROOT).unwrap();
    assert_eq!(saved.rows.len(), names.len());
    assert_eq!(saved.exact.unwrap().names, names);
    for suffix in ["stamp", "exact"] {
        let key = Sql::Text(format!("dev.ledger.{ROOT}.{suffix}"));
        let row = after["meta"].iter().find(|r| r[0] == key).unwrap();
        assert!(!meta.contains(row));
        meta.retain(|r| r[0] != key);
        meta.push(row.clone());
    }
    let withdrawn = Sql::Text(format!("{}{ROOT}", squeal_store::withdrawn::KEY));
    meta.retain(|r| r[0] != withdrawn);
    let listed = Sql::Text(format!("dev.ledger.{ROOT}.listed"));
    meta.retain(|r| r[0] != listed);
    meta.push(vec![listed, Sql::Text(inv.revision.to_string())]);
    // The D5 triggers mint random markers. Check rotation and format, and
    // compare every other meta value (including the witnesses) byte for byte.
    for key in [
        "closure-writes".to_string(),
        format!("states-marker.{ROOT}"),
    ] {
        let name = Sql::Text(key);
        let marker = after["meta"].iter().find(|r| r[0] == name).unwrap();
        assert!(!meta.contains(marker));
        assert!(
            matches!(&marker[1],Sql::Text(s) if s.len()==16 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        );
        meta.retain(|r| r[0] != name);
        meta.push(marker.clone());
    }
    meta.sort_by_key(|r| match &r[0] {
        Sql::Text(name) => name.clone(),
        _ => unreachable!(),
    });
    assert!(after["meta"] == meta);
    let mut states = before["known_states"].clone();
    // adopt assigns check IDs in path order. Only the first file changed.
    if inv.revision == 2 {
        assert_eq!(states.len(), inv.files.len() * 7);
    }
    for (i, r) in states.iter_mut().enumerate() {
        r[3] = Sql::Text(if i < 7 { "stale" } else { "current" }.into());
    }
    assert!(after["known_states"] == states);
}

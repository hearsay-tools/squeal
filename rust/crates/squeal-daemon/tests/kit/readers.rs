use super::*;
use rusqlite::OptionalExtension;
use squeal_engine::assembly::kit::{Distance, KitTrace};
use squeal_store::repos::TestFileRef;

pub(super) fn select(kit: &KitTrace, tests: &Value) -> Vec<TestFileRef> {
    array(tests)
        .iter()
        .map(|test| {
            let path = text(&test["path"]);
            let mut files = kit.listed.iter().filter(|f| f.path == path);
            let file = files
                .next()
                .unwrap_or_else(|| panic!("{path} not listed: {:?}", kit.listed));
            assert!(files.next().is_none(), "ambiguous test: {path}");
            file.clone()
        })
        .collect()
}

// A keyed reader may be transitive. Only this test's durable direct set
// proves a direct observation survived a worktree switch or restart.
fn marked(repo: &Repo, file: &TestFileRef, path: &str) -> bool {
    let raw: Option<String> = repo.read(|tx| {
        tx.query_row(
            "SELECT value FROM meta WHERE key=?",
            [format!("observedDirect.{}", file.project)],
            |row| row.get(0),
        )
        .optional()
    });
    raw.is_some_and(|s| {
        let sets = parse(&s).unwrap();
        sets.get(&file.path)
            .is_some_and(|paths| array(paths).iter().any(|p| text(p) == path))
    })
}

pub(super) fn closure(kit: &KitTrace, op: &Value) -> Vec<Value> {
    let path = text(&op["path"]);
    let listed = kit.environment_files.values().flatten().any(|p| p == path);
    select(kit, &op["of"])
        .iter()
        .map(|file| {
            let closure = &kit.closures[file];
            object! {
                "path" => &file.path, "held" => closure.held.iter().any(|p| p == path),
                "keyed" => closure.keyed.iter().any(|p| p == path), "listed" => listed,
            }
        })
        .collect()
}

pub(super) fn edit(repo: &Repo, kit: &KitTrace, op: &Value, step: &mut Object) {
    let edit = kit.edit.as_ref().unwrap();
    let path = &edit.path;
    if op["sameStat"].as_bool().unwrap() {
        assert_eq!(edit.hash_changed(), Some(true), "unchanged hash for {path}");
        step.insert("sameStat", edit.same_stat());
    } else {
        step.insert("sameStat", Value::Null);
    }
    let mut readers = vec![];
    for file in &select(kit, &op["reaches"]) {
        let closure = &kit.closures[file];
        let imports = closure
            .imports
            .iter()
            .map(|i| object! {"from" => &i.from, "name" => &i.name})
            .collect::<Vec<_>>();
        let affected = match edit.affected(file) {
            Distance::Direct => "direct",
            Distance::Transitive => "transitive",
            Distance::None => "none",
        };
        readers.push(object! {
            "path" => &file.path,
            "held" => closure.held.contains(path), "keyed" => closure.keyed.contains(path),
            "imports" => imports, "affected" => affected, "recreated" => edit.recreated(&file.project),
            "environment" => kit.environment_files[&file.project].contains(path),
            "marked" => marked(repo, file, path),
        });
    }
    step.insert("readers", readers);
}

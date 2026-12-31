//! What a removed worktree leaves in the three stores, and when it goes.
use super::super::faults::Fixture;
use super::*;
use removal::ROWS;
use rusqlite::{Connection, types::Value as Cell};
use squeal_keys::files::worktree_id;
use squeal_store::StoreKind;
use std::{collections::BTreeMap, fs, path::PathBuf};

const EACH: i64 = 300;
/// Rows about a worktree that outlive it: their age removes them (032-666 b).
const KEPT: [&str; 3] = ["results", "runs", "checkpoints"];

pub(super) fn open(f: &Fixture, kind: StoreKind) -> Connection {
    Connection::open(f.service.scratch.database(kind).unwrap()).unwrap()
}

fn tables(db: &Connection) -> Vec<String> {
    let sql = "SELECT m.name FROM sqlite_schema m JOIN pragma_table_info(m.name) c
        WHERE m.type='table' AND c.name='worktree_id' ORDER BY 1";
    let mut query = db.prepare(sql).unwrap();
    let rows = query.query_map([], |r| r.get(0)).unwrap();
    rows.collect::<rusqlite::Result<_>>().unwrap()
}

/// `EACH` rows of `id` in each table that names worktrees, whatever it is.
fn fill(db: &Connection, id: &str) {
    db.execute_batch("BEGIN").unwrap();
    for table in tables(db) {
        let mut info = db
            .prepare("SELECT name,type,pk FROM pragma_table_info(?,'main')")
            .unwrap();
        let columns: Vec<(String, String, i64)> = (info
            .query_map([&table], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
        let single = columns.iter().filter(|c| c.2 > 0).count() == 1;
        let names: Vec<_> = columns.iter().map(|c| c.0.as_str()).collect();
        let marks = vec!["?"; names.len()].join(",");
        let sql = format!(
            "INSERT OR IGNORE INTO main.{table}({}) VALUES ({marks})",
            names.join(",")
        );
        let mut insert = db.prepare(&sql).unwrap();
        for i in 0..EACH {
            let row = columns.iter().map(|(name, kind, pk)| match kind.as_str() {
                _ if name == "worktree_id" => Cell::Text(id.into()),
                // Two worktrees do not share an id of a row.
                "INTEGER" if single && *pk > 0 => Cell::Null,
                "INTEGER" => Cell::Integer(i),
                "REAL" => Cell::Real(1.0),
                "BLOB" => Cell::Blob(vec![1]),
                _ => Cell::Text(format!("{id}-{i}")),
            });
            insert.execute(rusqlite::params_from_iter(row)).unwrap();
        }
    }
    db.execute_batch("COMMIT").unwrap();
}

/// Rows about `id` by store and table.
fn left(f: &Fixture, id: &str) -> BTreeMap<String, i64> {
    let mut all = BTreeMap::new();
    for kind in StoreKind::ALL {
        let db = open(f, kind);
        let mut count = |name: &str, sql: String| {
            let n: i64 = db.query_row(&sql, [id], |r| r.get(0)).unwrap();
            if n > 0 {
                all.insert(format!("{} {name}", kind.file_name()), n);
            }
        };
        for table in tables(&db) {
            let sql =
                format!("SELECT count(*) FROM {table} WHERE worktree_id IN (?1,?1||' recount')");
            count(&table, sql);
        }
        count(
            "meta",
            "SELECT count(*) FROM meta WHERE instr(key,?)".into(),
        );
        if kind == Main {
            count(
                "worktrees",
                "SELECT count(*) FROM worktrees WHERE id=?".into(),
            );
        }
    }
    all
}

struct Bed {
    f: Fixture,
    /// Holds the worktrees `old` and `peer`.
    around: PathBuf,
    old: String,
    peer: String,
}

impl Bed {
    fn new() -> Self {
        let f = Fixture::new();
        let around = f.settings.root.parent().unwrap().join("trees");
        let ids = ["old", "peer"].map(|name| {
            let root = around.join(name);
            fs::create_dir_all(&root).unwrap();
            fs::write(root.join(".git"), "gitdir: x").unwrap();
            let root = root.to_str().unwrap();
            let id = worktree_id(root);
            let main = open(&f, Main);
            let sql = "INSERT INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES (?,?,'/c',0,1)";
            main.execute(sql, [&id, root]).unwrap();
            let sessions = format!(r#"{{"s\nmain":"{id}-generation"}}"#);
            let meta = |db: &Connection, key: &str, value: &str| {
                let sql = "INSERT INTO meta VALUES (?,?)";
                db.execute(sql, [key, value]).unwrap();
            };
            main.execute_batch("BEGIN").unwrap();
            for i in 0..EACH {
                meta(&main, &format!(r#"dev.results.["{id}","p","{i}.test.ts"]"#), "1");
            }
            for key in ["dev.ledger.ID.stamp", "dev.ledger.ID.exact", "notes.ID", "turn:ID"] {
                meta(&main, &key.replace("ID", &id), "1");
            }
            main.execute_batch("COMMIT").unwrap();
            meta(&main, &format!("dev.consumer-generation:{id}"), &sessions);
            meta(&main, &consumers_key(&id), "1");
            meta(&main, &format!("dev.lifecycle-lines:{id}-generation"), "1");
            meta(&main, &crate::context::seed_key(&id, "s\nmain"), "1");
            fill(&main, &id);
            let code = open(&f, Code);
            fill(&code, &id);
            fill(&code, &format!("{id} recount"));
            meta(&code, &format!("coverage:{id}:a.ts"), "1");
            meta(&code, &format!("pass:{id}"), "1");
            let lint = open(&f, Lint);
            fill(&lint, &id);
            meta(&lint, &format!("lint-cursor:{id}"), "1");
            meta(&lint, &format!("oxlint.cache:{root}"), "1");
            id
        });
        let [old, peer] = ids;
        Self {
            f,
            around,
            old,
            peer,
        }
    }
    fn cleaner(&self) -> Cleaner<'_> {
        Cleaner::new(&self.f.service)
    }
    fn delete(&self) {
        fs::remove_dir_all(self.around.join("old")).unwrap();
    }
    fn restore(&self) {
        fs::create_dir_all(self.around.join("old")).unwrap();
        fs::write(self.around.join("old/.git"), "gitdir: x").unwrap();
    }
    /// All of the three stores, but for the clone's own rows.
    fn others(&self) -> Vec<String> {
        let mut all = vec![];
        for kind in StoreKind::ALL {
            let db = open(&self.f, kind);
            let digest = crate::context::seed_key(&self.old, "s\nmain");
            let sql =
                "SELECT key FROM meta WHERE NOT instr(key,?1) AND key NOT IN (?2,'prune:last-at')
                AND NOT instr(key,'/trees/old') ORDER BY key";
            let mut query = db.prepare(sql).unwrap();
            let rows = query
                .query_map([&self.old, &digest], |r| r.get::<_, String>(0))
                .unwrap();
            all.extend(rows.map(Result::unwrap));
        }
        all
    }
}

fn consumers_key(id: &str) -> String {
    format!("dev.unfinished-stop:{id}-generation")
}

fn kept() -> BTreeMap<String, i64> {
    KEPT.map(|t| (format!("store.sqlite {t}"), EACH)).into()
}

pub(super) fn changes(f: &Fixture) -> u64 {
    f.service
        .writers
        .iter()
        .map(|w| w.stats().committed_changes)
        .sum()
}

#[test]
fn a_removed_worktree_leaves_the_stores_in_small_writes_and_only_its_results_stay() {
    let bed = Bed::new();
    let db = open(&bed.f, Main);
    db.execute("UPDATE main.test_file_keys SET project=?1||'-'||revision,path=?1||'-'||revision,key=?1||'-'||revision WHERE worktree_id=?2", [&bed.old,&bed.peer]).unwrap();
    db.execute("INSERT INTO test_files SELECT project,path,'[]',0,'static imports plus declared inputs',777,worktree_id FROM test_file_keys WHERE worktree_id=?",[&bed.old]).unwrap();
    db.execute("INSERT INTO test_file_list_walks SELECT project,path,key,'hash',777,worktree_id,777 FROM test_file_keys WHERE worktree_id=?",[&bed.old]).unwrap();
    let peer = left(&bed.f, &bed.peer);
    assert_eq!(left(&bed.f, &bed.old), peer);
    let others = bed.others();
    bed.delete();
    let mut cleaner = bed.cleaner();
    assert!(cleaner.look().unwrap().is_empty(), "one look is not enough");
    let gone = cleaner.look().unwrap();
    assert_eq!(gone.iter().map(|w| &w.id).collect::<Vec<_>>(), [&bed.old]);

    let mut removal = Removal::new(gone[0].clone());
    let mut before = changes(&bed.f);
    let mut steps = 0;
    while cleaner.step(&mut removal).unwrap() {
        steps += 1;
        let now = changes(&bed.f);
        // A deleted state also ends its row of `state_born` and moves a mark.
        assert!(
            now - before <= 3 * ROWS as u64,
            "{} rows in one write",
            now - before
        );
        before = now;
        // The next hook can read after any chunk, before the next publication.
        let trusted:i64=db.query_row("SELECT count(*) FROM test_files t JOIN test_file_list_walks w USING(project,path)
            JOIN test_file_keys k USING(project,path) WHERE k.worktree_id=t.updated_by AND k.key=w.key
            AND w.list_updated_by=t.updated_by AND t.updated_at=777 AND w.list_updated_at=777 AND w.recorded_at=777",[],|r|r.get(0)).unwrap();
        assert_eq!(trusted, EACH);
        let now = left(&bed.f, &bed.old);
        let listed = now.contains_key("store.sqlite worktrees");
        assert!(listed || now == kept(), "its own row goes last");
    }
    assert!(steps > 30, "{steps}");
    assert_eq!(left(&bed.f, &bed.old), kept());
    assert_eq!(left(&bed.f, &bed.peer), peer);
    assert_eq!(bed.others(), others);
    assert!(cleaner.look().unwrap().is_empty());
}

#[test]
fn no_step_reads_a_whole_table() {
    let f = Fixture::new();
    let mut tables = 0;
    for kind in StoreKind::ALL {
        let mut db = open(&f, kind);
        for line in removal::plans(&db.transaction().unwrap(), kind).unwrap() {
            assert!(line.starts_with("SEARCH "), "{} {line}", kind.file_name());
            tables += 1;
        }
    }
    assert!(tables > 30, "{tables}");
}

#[test]
fn a_folder_that_only_cannot_be_seen_is_not_a_removed_worktree() {
    let bed = Bed::new();
    let mut cleaner = bed.cleaner();
    let twice = |cleaner: &mut Cleaner<'_>| {
        cleaner.look().unwrap();
        cleaner.look().unwrap().len()
    };
    let aside = bed.around.with_file_name("aside");
    fs::rename(&bed.around, &aside).unwrap();
    assert_eq!(twice(&mut cleaner), 0, "nothing around it");
    fs::rename(&aside, &bed.around).unwrap();
    // Its disk is not mounted: git still has it, whatever the folders look like.
    let common = bed.f.service.scratch.common_dir().to_owned();
    let admin = common.join("worktrees/old");
    fs::create_dir_all(&admin).unwrap();
    let old = bed.around.join("old");
    fs::write(admin.join("gitdir"), format!("{}/.git\n", old.display())).unwrap();
    bed.delete();
    assert_eq!(twice(&mut cleaner), 0, "git has it");
    fs::create_dir(&old).unwrap();
    assert_eq!(twice(&mut cleaner), 0, "an empty mount point");
    let up = "../".repeat(admin.components().count() - 1);
    let relative = format!("{up}{}/.git\n", old.strip_prefix("/").unwrap().display());
    fs::write(admin.join("gitdir"), relative).unwrap();
    assert_eq!(twice(&mut cleaner), 0, "`worktree.useRelativePaths`");
    // What git has cannot be read.
    fs::rename(admin.join("gitdir"), admin.join("aside")).unwrap();
    assert_eq!(twice(&mut cleaner), 0, "nobody knows");
    fs::remove_dir_all(&admin).unwrap();
    bed.restore();
    cleaner.look().unwrap();
    // Away at one look, back at the next, away again.
    for _ in 0..2 {
        bed.delete();
        assert!(cleaner.look().unwrap().is_empty());
        bed.restore();
        assert!(cleaner.look().unwrap().is_empty());
    }
    bed.delete();
    assert_eq!(twice(&mut cleaner), 1);
}

#[test]
fn a_worktree_that_is_back_between_two_steps_keeps_the_rest() {
    let bed = Bed::new();
    bed.delete();
    let mut cleaner = bed.cleaner();
    cleaner.look().unwrap();
    let gone = cleaner.look().unwrap().remove(0);
    let mut removal = Removal::new(gone);
    // Into the main store: the proof of its ledger is gone, its files are not.
    while left(&bed.f, &bed.old).contains_key("store.sqlite consumers") {
        assert!(cleaner.step(&mut removal).unwrap());
    }
    bed.restore();
    let before = left(&bed.f, &bed.old);
    assert!(!cleaner.step(&mut removal).unwrap());
    assert_eq!(left(&bed.f, &bed.old), before);
    assert_eq!(before["store.sqlite worktrees"], 1);
    let sql = "SELECT count(*) FROM meta WHERE key LIKE 'dev.ledger.'||?||'.%'";
    let proof: i64 = (open(&bed.f, Main).query_row(sql, [&bed.old], |r| r.get(0))).unwrap();
    assert_eq!(proof, 0);
}

/// A stop between any two steps: the next daemon finds the worktree again.
#[test]
fn the_next_cleaner_goes_on_after_a_stop() {
    let bed = Bed::new();
    bed.delete();
    // From store to store it takes more steps to find the first row that is left.
    let mut stops = 0;
    loop {
        let mut cleaner = bed.cleaner();
        cleaner.look().unwrap();
        let Some(gone) = cleaner.look().unwrap().pop() else {
            break;
        };
        let mut removal = Removal::new(gone);
        stops += 1;
        for _ in 0..4 * stops {
            if !cleaner.step(&mut removal).unwrap() {
                break;
            }
        }
    }
    assert!(stops > 4, "{stops}");
    assert_eq!(left(&bed.f, &bed.old), kept());
}

#[test]
fn the_thread_cleans_by_itself_and_ends_with_the_daemon() {
    let bed = Bed::new();
    bed.delete();
    thread::scope(|s| {
        s.spawn(|| bed.cleaner().run(TICK, TICK));
        super::super::faults::repo::wait(|| left(&bed.f, &bed.old) == kept());
        bed.f.service.registry.lock().unwrap().stopping = true;
    });
}

/// On a slow disk one read of a large store took longer than the caller of a
/// stop waits (beta.135).
#[test]
fn a_read_under_way_gives_way_to_a_stop() {
    let bed = Bed::new();
    let service = &bed.f.service;
    let count = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<30000000)
        SELECT count(*) FROM n";
    let mut cleaner = bed.cleaner();
    let mut whole = false;
    let read = cleaner.read(Main, |tx, _| {
        service.registry.lock().unwrap().stop();
        let count = tx.query_row(count, [], |r| r.get::<_, i64>(0));
        whole = count.is_ok();
        count
    });
    assert!(!whole);
    assert_eq!(read.unwrap_err().kind(), io::ErrorKind::Interrupted);
    // The search for what `meta` has of a removed worktree is one more.
    bed.delete();
    let more = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<999)
        INSERT INTO meta SELECT 'more '||i,'' FROM n";
    open(&bed.f, Code).execute(more, []).unwrap();
    let before = left(&bed.f, &bed.old);
    let root = bed.around.join("old").to_str().unwrap().to_owned();
    let id = bed.old.clone();
    let step = cleaner.step(&mut Removal::new(Worktree { id, root }));
    assert_eq!(step.unwrap_err().kind(), io::ErrorKind::Interrupted);
    assert_eq!(left(&bed.f, &bed.old), before);
}

/// It comes back with less, until a read is through.
#[test]
fn a_page_of_old_rows_gives_way_to_an_edit() {
    let bed = Bed::new();
    let service = &bed.f.service;
    let mut cleaner = bed.cleaner();
    let mut pages = vec![];
    // An edit waits (1), a hook is under way (2), then nothing does.
    let read = |cleaner: &mut Cleaner<'_>, pages: &mut Vec<usize>| {
        cleaner.read(Main, |tx, most| {
            pages.push(most);
            let call = (pages.len() == 2).then(|| super::super::Call::new(&service.calls));
            service.registry.lock().unwrap().changing = pages.len() == 1;
            service.gives_way();
            service.registry.lock().unwrap().changing = false;
            drop(call);
            tx.query_row(
                "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<9999)
                    SELECT count(*) FROM n",
                [],
                |r| r.get::<_, i64>(0),
            )
        })
    };
    for _ in 0..3 {
        assert_eq!(read(&mut cleaner, &mut pages).unwrap(), 9999);
    }
    assert_eq!(pages, [512, 256, 128, 256, 512]);
}

#[test]
fn the_hour_belongs_to_one_process_of_the_clone() {
    let bed = Bed::new();
    bed.delete();
    let mark = |at: Option<i64>| {
        let sql = "INSERT OR REPLACE INTO meta VALUES ('prune:last-at',?)";
        open(&bed.f, Main)
            .execute(sql, [at.unwrap().to_string()])
            .unwrap();
    };
    let now = hooks::now().unwrap();
    let hour = HOUR.as_millis() as i64;
    let mut cleaner = bed.cleaner();
    for (at, ours) in [
        (now, false),
        (now - hour / 2, false),
        (now - hour - 1, true),
        // The clock moved back.
        (now + hour, true),
    ] {
        mark(Some(at));
        cleaner.taken = None;
        assert_eq!(cleaner.claim().unwrap(), ours, "{}", at - now);
    }
    // Its own hour goes on with the next worktree.
    assert!(cleaner.claim().unwrap());
    // The stable took it since.
    mark(Some(now - 1));
    cleaner.look().unwrap();
    let gone = cleaner.look().unwrap().remove(0);
    let before = left(&bed.f, &bed.old);
    assert!(!cleaner.remove(gone).unwrap());
    assert_eq!(left(&bed.f, &bed.old), before);
}

#[test]
fn a_step_waits_for_a_free_moment_and_an_hour_ends_the_wait() {
    let bed = Bed::new();
    let service = &bed.f.service;
    let mut cleaner = bed.cleaner();
    let long_ago = Instant::now().checked_sub(HOUR).unwrap();
    // Whether a step may go within some looks.
    let free = |cleaner: &mut Cleaner<'_>| {
        thread::scope(|s| {
            let wait = s.spawn(|| cleaner.moment().is_ok());
            thread::sleep(4 * TICK);
            let free = wait.is_finished();
            if !free {
                service.registry.lock().unwrap().stopping = true;
            }
            wait.join().unwrap();
            service.registry.lock().unwrap().stopping = false;
            free
        })
    };
    assert!(free(&mut cleaner));
    // A test runs, or a worktree starts.
    service.registry.lock().unwrap().changing = true;
    assert!(!free(&mut cleaner));
    cleaner.since = long_ago;
    assert!(free(&mut cleaner), "beside the runs after an hour");
    assert!(cleaner.since == long_ago, "and until a moment is free");
    // Never beside a hook.
    let hook = super::super::Call::new(&service.calls);
    assert!(!free(&mut cleaner));
    drop(hook);
    service.registry.lock().unwrap().changing = false;
    assert!(free(&mut cleaner));
    assert!(cleaner.since > long_ago);
}

/// The real engine of a worktree that the daemon serves.
#[test]
fn a_worktree_in_the_daemon_is_left_alone_and_its_engine_ends_the_wait() {
    let bed = Bed::new();
    bed.f.register();
    let root = bed.f.settings.root.to_str().unwrap().to_owned();
    let ours = Worktree {
        id: worktree_id(&root),
        root,
    };
    let mut cleaner = bed.cleaner();
    assert!(cleaner.held(&ours));
    let before = left(&bed.f, &ours.id);
    assert!(cleaner.remove(ours.clone()).unwrap());
    assert!(before.contains_key("store.sqlite worktrees") || before.is_empty());
    assert!(left(&bed.f, &ours.id).contains_key("store.sqlite worktrees") || before.is_empty());
    super::super::faults::repo::wait(|| bed.f.service.registry.lock().unwrap().rests());
}

/// 032-1311. Shared by all clones, so one look an hour is enough for each. That
/// a daemon knows the folders is `daemon::host_cache` of the command line's tests.
#[test]
fn the_cache_of_the_test_hosts_is_trimmed_once_an_hour() {
    static GIVEN: std::sync::Mutex<BTreeSet<PathBuf>> = std::sync::Mutex::new(BTreeSet::new());
    let f = Fixture::new();
    let t = tempfile::tempdir().unwrap();
    let dirs = ["a", "b"].map(|name| t.path().join(name));
    let uid = rustix::process::geteuid().as_raw();
    let version = |dir: &PathBuf| dir.join(format!("v26.13.0-x64-310b2ce3-{uid}"));
    for dir in &dirs {
        fs::create_dir_all(version(dir)).unwrap();
        let own = std::os::unix::fs::PermissionsExt::from_mode(0o700);
        fs::set_permissions(dir, own).unwrap();
    }
    let fill = || {
        for n in 0..8 {
            let path = version(&dirs[n % 2]).join(format!("0000000{n}"));
            let mut file = fs::File::create(path).unwrap();
            std::io::Write::write_all(&mut file, &[1; 8192]).unwrap();
            file.sync_all().unwrap();
        }
    };
    let files = || {
        dirs.each_ref()
            .map(|dir| fs::read_dir(version(dir)).unwrap().count())
    };
    let give = |dirs: &[PathBuf]| GIVEN.lock().unwrap().extend(dirs.iter().cloned());
    let mut cleaner = Cleaner::new(&f.service);
    cleaner.host_cache.most = 1;
    cleaner.host_cache.given = || std::mem::take(&mut *GIVEN.lock().unwrap());
    fill();
    // No host was started: a daemon at rest does not even look.
    cleaner.round().unwrap();
    assert_eq!(files(), [4, 4]);
    assert!(cleaner.host_cache.last.is_none());
    // A folder that is none does not keep the others from it.
    give(&["/dev/null".into(), t.path().join("none")]);
    give(&dirs);
    cleaner.round().unwrap();
    assert_eq!(files(), [0, 0]);
    fill();
    give(&dirs[..1]);
    cleaner.round().unwrap();
    assert_eq!(files(), [4, 4]);
    cleaner.host_cache.last = Instant::now().checked_sub(HOUR);
    cleaner.round().unwrap();
    assert_eq!(files(), [0, 4]);
}

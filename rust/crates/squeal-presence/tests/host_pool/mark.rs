//! Demand marks: TypeScript's bytes and parse, atomic publication, fresh peer reads, cleanup.

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, UNIX_EPOCH};

use squeal_json::JsString;
use squeal_presence::host::pool::{
    ExecMark, MARK_FRESH_MS, PoolMark, ProjectCap, clear_mark, mark_file, read_marks, write_mark,
};

use crate::common::{TempDir, wall_ms};

pub fn js(text: &str) -> JsString {
    JsString::from(text)
}

pub fn bare(id: &str) -> PoolMark {
    PoolMark {
        id: js(id),
        want: 0,
        grant: 0,
        since: None,
        project: None,
        slow: false,
        least: None,
        cores: None,
        background: None,
        exec: None,
    }
}

/// Every field, `cores` 1.005 (`Math.round(100.49999999999999)` is 100).
pub fn full() -> PoolMark {
    PoolMark {
        want: 3,
        grant: 2,
        since: Some(1_700_000_000_000.0),
        project: Some(ProjectCap {
            id: js("/repo"),
            slots: 4,
        }),
        slow: true,
        least: Some(2),
        cores: Some(1.005),
        background: Some(1),
        ..bare("0123456789abcdef")
    }
}

pub fn exec() -> PoolMark {
    PoolMark {
        want: 1,
        since: Some(5.0),
        cores: Some(0.125),
        background: Some(0),
        exec: Some(ExecMark {
            pid: 42,
            permit_index: None,
            worktree_id: js("w"),
            command: js("pnpm test"),
        }),
        ..bare("exec.0123456789abcdef")
    }
}

pub fn runner_host() -> PoolMark {
    PoolMark {
        want: 2,
        grant: 2,
        since: None,
        // 2.345 * 100 is 234.50000000000003: TypeScript writes 2.35 (`ts::marks_are_the_same_bytes...`).
        cores: Some(2.345),
        background: Some(2),
        ..bare("runner-host:/srv/tree/root")
    }
}

#[test]
fn bodies_are_typescripts_bytes() {
    assert_eq!(
        full().body(),
        "{\"v\":1,\"id\":\"0123456789abcdef\",\"want\":3,\"grant\":2,\"since\":1700000000000,\
         \"project\":{\"id\":\"/repo\",\"slots\":4},\"slow\":true,\"least\":2,\"cores\":1,\
         \"background\":1}\n"
    );
    let mut least_one = bare("wt");
    least_one.least = Some(1);
    assert_eq!(
        least_one.body(),
        "{\"v\":1,\"id\":\"wt\",\"want\":0,\"grant\":0,\"since\":null,\"project\":null}\n"
    );
    assert_eq!(
        exec().body(),
        "{\"v\":1,\"id\":\"exec.0123456789abcdef\",\"want\":1,\"grant\":0,\"since\":5,\
         \"project\":null,\"cores\":0.13,\"background\":0,\"kind\":\"exec\",\"pid\":42,\
         \"permitIndex\":null,\"worktreeId\":\"w\",\"command\":\"pnpm test\"}\n"
    );
    assert_eq!(
        runner_host().body(),
        "{\"v\":1,\"id\":\"runner-host:/srv/tree/root\",\"want\":2,\"grant\":2,\"since\":null,\
         \"project\":null,\"cores\":2.35,\"background\":2}\n"
    );
}

#[test]
fn a_mark_file_is_named_by_its_ids_hash() {
    // sha256("abc") = ba7816bf8f01cfea...
    assert_eq!(mark_file(&js("abc")), "pool.mark.ba7816bf8f01cfea");
}

#[test]
fn parse_keeps_what_parse_mark_keeps() {
    for (mark, cores) in [
        (full(), Some(1.0)),
        (exec(), Some(0.13)),
        (runner_host(), Some(2.35)),
        (bare("wt"), None),
    ] {
        let expected = PoolMark {
            cores,
            ..mark.clone()
        };
        assert_eq!(PoolMark::parse(&mark.body()), Some(expected));
    }
    let base = r#""id":"wt","want":1,"grant":0"#;
    let parse = |rest: &str| PoolMark::parse(&format!("{{{base},{rest}}}"));
    // Missing, wrong or negative required fields: no mark.
    for refused in [
        r#"{"id":"wt","want":1,"grant":0}"#,
        r#"{"id":"wt","want":1,"grant":0,"since":"1"}"#,
        r#"{"id":1,"want":1,"grant":0,"since":null}"#,
        r#"{"id":"wt","want":-1,"grant":0,"since":null}"#,
        r#"{"id":"wt","want":1.5,"grant":0,"since":null}"#,
        r#"{"id":"wt","want":1,"since":null}"#,
        r#"["wt"]"#,
        "null",
        "{",
        "",
    ] {
        assert_eq!(PoolMark::parse(refused), None, "{refused}");
    }
    // Malformed optional fields are dropped, the mark kept.
    let kept = parse(
        r#""since":-2.5,"project":{"id":"p"},"slow":"yes","least":1,"cores":-1,"background":1.5,
            "kind":"exec","pid":3,"worktreeId":"w","command":"c""#,
    )
    .unwrap();
    assert_eq!(
        kept,
        PoolMark {
            want: 1,
            since: Some(-2.5),
            ..bare("wt")
        }
    );
    let integral =
        parse(r#""since":null,"least":3.0,"background":2,"project":{"id":"p","slots":2.0}"#)
            .unwrap();
    assert_eq!(integral.least, Some(3));
    assert_eq!(integral.project.unwrap().slots, 2);
    let waiting = parse(
        r#""since":1,"kind":"exec","pid":3,"permitIndex":null,"worktreeId":"w","command":"c""#,
    )
    .unwrap();
    assert_eq!(waiting.exec.unwrap().permit_index, None);
}

fn mtime_ms(path: &Path) -> f64 {
    let stat = fs::metadata(path).unwrap();
    stat.mtime() as f64 * 1000.0 + stat.mtime_nsec() as f64 / 1e6
}

#[test]
fn a_mark_is_published_whole_and_private_and_read_by_peers() {
    let base = TempDir::new("mark-publish");
    let pool = base.pool();
    let dir = pool.path();
    for mark in [full(), exec(), runner_host()] {
        write_mark(dir, &mark).unwrap();
    }
    let path = dir.join(mark_file(&full().id));
    assert_eq!(fs::read_to_string(&path).unwrap(), full().body());
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let mut tmp = path.clone().into_os_string();
    tmp.push(".tmp");
    assert!(!Path::new(&tmp).exists());

    let now = wall_ms() as f64;
    let mut read = read_marks(dir, &[&js("reader")], now).unwrap();
    read.sort_by(|a, b| a.id.to_string_lossy().cmp(&b.id.to_string_lossy()));
    let ids: Vec<String> = read.iter().map(|m| m.id.to_string_lossy().into()).collect();
    assert_eq!(
        ids,
        [
            "0123456789abcdef",
            "exec.0123456789abcdef",
            "runner-host:/srv/tree/root"
        ]
    );
    // Its own ids are left out, by file and by the id a mark states.
    fs::write(dir.join("pool.mark.elsewhere"), bare("reader-2").body()).unwrap();
    let own = [&full().id, &js("reader-2")];
    let read = read_marks(dir, &own, now).unwrap();
    assert_eq!(read.len(), 2);
    assert!(read.iter().all(|m| !own.contains(&&m.id)));

    // A rewrite replaces it; a clear removes it, twice without error.
    let mut grown = full();
    grown.grant = 3;
    write_mark(dir, &grown).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), grown.body());
    clear_mark(dir, &full().id).unwrap();
    clear_mark(dir, &full().id).unwrap();
    assert!(!path.exists());
}

#[test]
fn a_mark_is_fresh_for_30_s_of_wall_clock_after_its_mtime() {
    let base = TempDir::new("mark-fresh");
    let pool = base.pool();
    write_mark(pool.path(), &full()).unwrap();
    let path = pool.path().join(mark_file(&full().id));
    let at = UNIX_EPOCH + Duration::from_millis(1_700_000_000_500) + Duration::from_nanos(250_000);
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(at)
        .unwrap();
    let written = mtime_ms(&path);
    assert_eq!(written, 1_700_000_000_500.25);
    let read = |now: f64| {
        read_marks(pool.path(), &[&js("reader")], now)
            .unwrap()
            .len()
    };
    assert_eq!(read(written + MARK_FRESH_MS - 0.25), 1);
    assert_eq!(read(written + MARK_FRESH_MS), 0, "30 s old is stale");
    assert_eq!(
        read(written - 60_000.0),
        1,
        "a clock behind the mtime reads it fresh"
    );
}

#[test]
fn reads_skip_tmp_files_other_names_links_fifos_and_garbage() {
    let base = TempDir::new("mark-skip");
    let pool = base.pool();
    let dir = pool.path();
    let elsewhere = base.0.join("elsewhere.json");
    fs::write(&elsewhere, bare("linked").body()).unwrap();
    fs::write(dir.join("pool.mark.half.tmp"), bare("half").body()).unwrap();
    fs::write(dir.join("pool.0.lock.mark"), bare("name").body()).unwrap();
    fs::write(dir.join("pool.mark.garbage"), "{\"v\":1,").unwrap();
    symlink(&elsewhere, dir.join("pool.mark.link")).unwrap();
    fs::hard_link(&elsewhere, dir.join("pool.mark.hard")).unwrap();
    let fifo = Command::new("mkfifo")
        .arg(dir.join("pool.mark.fifo"))
        .status()
        .unwrap();
    assert!(fifo.success());
    fs::create_dir(dir.join("pool.mark.dir")).unwrap();
    write_mark(dir, &bare("real")).unwrap();
    let read = read_marks(dir, &[], wall_ms() as f64).unwrap();
    assert_eq!(read, [bare("real")], "and the FIFO did not block");
    assert!(read_marks(&base.0.join("missing"), &[], 0.0).is_err());
}

#[test]
fn a_planted_tmp_is_replaced_never_written_through() {
    let base = TempDir::new("mark-tmp");
    let pool = base.pool();
    let dir = pool.path();
    let path = dir.join(mark_file(&full().id));
    let mut tmp = path.clone().into_os_string();
    tmp.push(".tmp");

    // A crashed writer's `.tmp`, readable by others: replaced by a private file.
    fs::write(&tmp, "old").unwrap();
    fs::set_permissions(&tmp, fs::Permissions::from_mode(0o644)).unwrap();
    write_mark(dir, &full()).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), full().body());
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );

    // A symbolic link and a hard link: the other file is untouched.
    let victim = base.0.join("victim");
    let links: [fn(&Path, &Path) -> std::io::Result<()>; 2] = [
        |from, to| symlink(from, to),
        |from, to| fs::hard_link(from, to),
    ];
    for link in links {
        fs::write(&victim, "keep").unwrap();
        link(&victim, Path::new(&tmp)).unwrap();
        write_mark(dir, &full()).unwrap();
        assert_eq!(fs::read(&victim).unwrap(), b"keep");
        assert_eq!(fs::read_to_string(&path).unwrap(), full().body());
        assert!(!Path::new(&tmp).exists());
    }
}

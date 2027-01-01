use super::*;

// 032-354: an edit during a long local Vitest backlog tier lists on a second
// instance (H1). The tier (F0) keeps its own session (H0) through its ack.
// Listing is not completion: only F0's own report, proven on H0, settles a file.

pub(super) fn busy(t: &Scratch, reg: Registration) -> WorktreeEngine {
    busy_with(t, reg, r#"{"coverage":{"enabled":false}}"#)
}

pub(super) fn busy_with(t: &Scratch, reg: Registration, config: &str) -> WorktreeEngine {
    busy_from(t, reg, config, Seed::default())
}

/// `seed`: what is known from before.
pub(super) fn busy_from(
    t: &Scratch,
    reg: Registration,
    config: &str,
    seed: Seed,
) -> WorktreeEngine {
    install(t);
    t.write("squeal.config.json", config);
    t.write(
        "vitest.config.mjs",
        r#"import {appendFileSync} from 'node:fs';
appendFileSync('../starts', `${process.pid}\n`);
export default {test:{cache:false,include:['*.test.mjs'],maxWorkers:2}};"#,
    );
    t.write(
        "slow.test.mjs",
        r#"import {it} from 'vitest';
import {existsSync,writeFileSync} from 'node:fs';
it('slow',{timeout:60000},async()=>{if(existsSync('../entered'))return;writeFileSync('../entered','');
while(existsSync('../gate')) await new Promise(r=>setTimeout(r,10));});"#,
    );
    t.write("leaf.mjs", "export default 1;");
    t.write(
        "leaf.test.mjs",
        "import {it,expect} from 'vitest'; import n from './leaf.mjs'; it('leaf',()=>expect(n).toBe(1));",
    );
    t.write(
        "other.test.mjs",
        "import {it} from 'vitest'; it('other',()=>{});",
    );
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    fs::write(t.0.join("gate"), "").unwrap();
    WorktreeEngine::start(reg, seed, 0).unwrap()
}

// Native hints debounce on the engine clock, so it must advance.
pub(crate) fn now() -> u64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

pub(super) fn ready(e: &mut WorktreeEngine) {
    settle(e, -1);
}

/// The next result batch, on the advancing clock.
pub(super) fn outcome(e: &mut WorktreeEngine) -> ResultBatch {
    let end = Instant::now() + Duration::from_secs(12);
    loop {
        if let Some(batch) = pump(e, now()) {
            return batch;
        }
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        assert!(Instant::now() < end, "no result: {:?}", e.status());
        std::thread::sleep(Duration::from_millis(4));
    }
}

pub(super) fn starts(t: &Scratch) -> Vec<i64> {
    fs::read_to_string(t.0.join("starts"))
        .unwrap_or_default()
        .lines()
        .map(|l| l.parse().unwrap())
        .collect()
}

/// Pump until a revision after `after` is ready, with the engine's state on failure.
pub(super) fn settle(e: &mut WorktreeEngine, after: i64) {
    let end = Instant::now() + Duration::from_secs(12);
    loop {
        pump(e, now());
        let c = e.control();
        assert!(c.problem.is_none(), "{:?}", e.status());
        if c.ready && c.revision > after {
            return;
        }
        assert!(
            Instant::now() < end,
            "not ready after {after}: {:?}",
            e.status()
        );
        std::thread::sleep(Duration::from_millis(4));
    }
}

pub(crate) use crate::contract::alive;

pub(super) fn file(e: &WorktreeEngine, path: &str) -> squeal_engine::assembly::FileStatus {
    e.status()
        .files
        .into_iter()
        .find(|f| f.file.path == path)
        .unwrap()
}

/// Start the whole tree as one local backlog tier and wait until its slow
/// file blocks on the gate, with every other file of it already ended.
pub(super) fn backlog(t: &Scratch, e: &mut WorktreeEngine) -> squeal_scheduler::RunId {
    ready(e);
    let files: Vec<_> = e.status().files.into_iter().map(|f| f.file).collect();
    e.request_backlog(&files).unwrap();
    until(|| {
        pump(e, now());
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        e.active_tier().is_some() && t.0.join("entered").exists()
    });
    let tier = e.active_tier().unwrap();
    assert_eq!(tier.kind, Kind::Backlog);
    assert_eq!(tier.files.len(), 3);
    tier.id
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn edit_lists_beside_a_busy_backlog_tier_which_keeps_its_session() {
    let t = Scratch::new("busy");
    let mut e = busy(&t, t.reg());
    let f0 = backlog(&t, &mut e);
    // A hold keeps F0 against the edit's queued work; discovery still runs.
    e.hold_until(Some(u64::MAX));
    let h0 = starts(&t);
    assert_eq!(h0.len(), 1);
    // Timer-only traffic does not start a second instance or list.
    e.reconcile();
    let until_quiet = Instant::now() + Duration::from_millis(500);
    while Instant::now() < until_quiet {
        pump(&mut e, now());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(starts(&t), h0);
    assert!(!e.control().ready);
    // The leaf already passed in F0 at its old key. Edit it.
    let rev = e.control().revision;
    t.write("leaf.mjs", "export default 2;");
    settle(&mut e, rev);
    // Discovery ended while F0 still runs on H0: not a completion.
    assert!(t.0.join("gate").exists());
    assert_eq!(e.active_tier().unwrap().id, f0);
    assert!(e.control().running);
    let both = starts(&t);
    assert_eq!(both.len(), 2, "one listing instance");
    assert!(alive(both[0]) && alive(both[1]));
    assert_eq!(e.status().hosts, [both[1]]);
    assert!(!file(&e, "leaf.test.mjs").current);
    // A second edit during the same flight reuses H1.
    let rev = e.control().revision;
    t.write("leaf.mjs", "export default 3;");
    settle(&mut e, rev);
    assert_eq!(starts(&t).len(), 2);
    // F0's own report settles slow and other. Its K0 leaf run cannot.
    fs::remove_file(t.0.join("gate")).unwrap();
    let batch = outcome(&mut e);
    let decision = |p: &str| {
        batch
            .files
            .iter()
            .find(|r| r.file.path == p)
            .map(|r| r.decision)
    };
    assert_eq!(decision("slow.test.mjs"), Some(Decision::Accepted));
    assert_eq!(decision("other.test.mjs"), Some(Decision::Accepted));
    assert_ne!(decision("leaf.test.mjs"), Some(Decision::Accepted));
    e.hold_until(None);
    // H0 retires after F0's ack, never before.
    until(|| {
        pump(&mut e, now());
        !alive(both[0])
    });
    // The leaf now runs at K1 on H1 and fails.
    let next = outcome(&mut e);
    let leaf = next
        .files
        .iter()
        .find(|r| r.file.path == "leaf.test.mjs")
        .unwrap();
    assert_eq!(leaf.decision, Decision::Accepted);
    assert!(leaf.states.iter().any(|s| s.outcome == Outcome::Fail));
    assert_eq!(starts(&t).len(), 2, "no further instance");
    assert_eq!(e.status().hosts, [both[1]]);
    e.shutdown().unwrap();
    assert!(!alive(both[1]));
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_detached_session_proves_its_own_environment() {
    for mode in ["disagree", "reject"] {
        let t = Scratch::new(&format!("busy-{mode}"));
        let mut reg = t.reg();
        let bundle = squeal_json::Value::from(reg.cli.to_str().unwrap());
        let prefix = squeal_json::Value::from(squeal_wire::MARKER);
        reg.cli = t.0.join("wrap.mjs");
        // Only H0 (the first instance) answers its environment differently.
        let wrapper = r#"
import {existsSync,readFileSync} from 'node:fs';
const write = process.stdout.write.bind(process.stdout);
process.stdout.write = (chunk, ...rest) => {
    const line = String(chunk);
    const h0 = existsSync('../starts') && readFileSync('../starts','utf8').split('\n')[0] === String(process.pid);
    if (line.startsWith(prefix) && h0 && existsSync('../h0-env')) {
        const frame = JSON.parse(line.slice(prefix.length));
        if (frame.r?.[0]?.runnerVersion) {
            if (readFileSync('../h0-env','utf8') === 'reject') {
                delete frame.r;
                frame.e = {message:'h0 environment failed'};
            } else frame.r[0].adapterVersion += '-h0';
        }
        return write(prefix + JSON.stringify(frame) + '\n', ...rest);
    }
    return write(chunk, ...rest);
};
await import(bundle);
"#;
        fs::write(
            &reg.cli,
            format!("const bundle={bundle}, prefix={prefix};\n{wrapper}"),
        )
        .unwrap();
        let mut e = busy(&t, reg);
        let f0 = backlog(&t, &mut e);
        e.hold_until(Some(u64::MAX));
        let rev = e.control().revision;
        t.write("leaf.mjs", "export default 2;");
        settle(&mut e, rev);
        assert_eq!(starts(&t).len(), 2, "{mode}");
        fs::write(t.0.join("h0-env"), mode).unwrap();
        fs::remove_file(t.0.join("gate")).unwrap();
        let batch = outcome(&mut e);
        assert!(
            batch.files.iter().all(|r| r.decision != Decision::Accepted),
            "{mode}: {:?}",
            batch.files
        );
        assert_ne!(e.active_tier().map(|t| t.id), Some(f0));
        // H1 stays clean and current; the next tiers settle on it.
        assert!(e.control().problem.is_none(), "{mode}");
        e.shutdown().unwrap();
    }
}

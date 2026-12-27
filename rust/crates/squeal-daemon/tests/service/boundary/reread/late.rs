//! Probe: a wait that answers "pending" for a failure that no Stop told. What
//! does the session hear after it, when, and what does the store hold?
use super::*;
use crate::hook_read::{BEFORE_STORE, DEFERRED};
use crate::service::hooks::drive::Step;
use std::io::Write as _;

thread_local! {
    /// The second run of the failure has a gate of its own.
    pub(super) static SECOND: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn say(line: &str) {
    let Some(path) = std::env::var_os("LATE_LOG") else {
        return;
    };
    let mut open = fs::OpenOptions::new();
    let mut file = open.create(true).append(true).open(path).unwrap();
    file.write_all(format!("{line}\n").as_bytes()).unwrap();
}

fn count(text: Option<String>) -> usize {
    text.map_or(0, |text| text.matches("PASS -> FAIL").count())
}

fn tree(p: &Pair) -> String {
    squeal_store::layout::worktree_id_of_real_path(p.f.settings.root.to_str().unwrap())
}

const STATE: [(&str, &str); 6] = [
    (
        "meta",
        "SELECT key||'='||substr(value,1,260) FROM meta WHERE instr(key,?)>0",
    ),
    (
        "told",
        "SELECT check_id||' '||outcome||' '||session_id FROM consumer_views WHERE worktree_id=?",
    ),
    (
        "moves",
        "SELECT id||' '||check_id||' '||coalesce(from_outcome,'-')||'>'||to_outcome
         FROM transitions WHERE worktree_id=?",
    ),
    (
        "known",
        "SELECT check_id||' '||outcome FROM known_states WHERE worktree_id=?",
    ),
    (
        "keys",
        "SELECT path||' '||coalesce(pending,'-') FROM test_file_keys WHERE worktree_id=?",
    ),
    (
        "runs",
        "SELECT started_at||'-'||coalesce(ended_at,'open') FROM runs WHERE worktree_id=?",
    ),
];

fn state(p: &Pair) -> String {
    let wt = tree(p);
    writer::snapshot(&p.f.service.scratch, StoreKind::Main, |tx| {
        let mut out = Vec::new();
        for (name, sql) in STATE {
            let rows = tx.prepare(sql).and_then(|mut s| {
                s.query_map([&wt], |r| r.get::<_, Option<String>>(0))?
                    .collect::<rusqlite::Result<Vec<_>>>()
            });
            out.push(format!("    {name}: {rows:?}"));
        }
        Ok(out.join("\n"))
    })
    .unwrap()
}

/// Asks again as the client does (`invocation::native::controls::poll`).
fn follow(
    p: &Pair,
    waits: &Hook,
    mut reply: Result<Reply, Refusal>,
    limit: Duration,
) -> (usize, String) {
    let from = Instant::now();
    let mut asked = 0;
    loop {
        match reply {
            Ok(Reply::Pending { wait, retry_ms }) => {
                if from.elapsed() > limit {
                    return (0, format!("pending after {asked} polls"));
                }
                thread::sleep(Duration::from_millis(retry_ms.into()));
                asked += 1;
                let action = Action::Poll(wait);
                let poll = Hook {
                    action,
                    ..waits.clone()
                };
                reply = call(&p.f, &p.id, poll);
            }
            Ok(Reply::Answer { report, answer, .. }) => {
                if let Some(report) = report {
                    vote(&p.f, &p.id, waits, report, true);
                }
                let told = match answer {
                    Answer::Wake(text) => count(Some(text.as_str().unwrap().to_owned())),
                    _ => 0,
                };
                let took = from.elapsed().as_millis();
                return (told, format!("answered after {asked} polls, {took} ms"));
            }
            Ok(_) => return (0, "another reply".into()),
            Err(e) => return (0, format!("{e:?} after {asked} polls")),
        }
    }
}

fn prompt(p: &Pair) -> usize {
    let hook = event(
        Harness::ClaudeCode,
        "main",
        None,
        Event::Prompt { interactive: true },
    );
    let reply = call(&p.f, &p.id, hook.clone()).unwrap();
    if let Reply::Answer {
        report: Some(r), ..
    } = &reply
    {
        vote(&p.f, &p.id, &hook, r.clone(), true);
    }
    count(news(reply))
}

fn new_wait() -> Hook {
    let waits = Event::Wait { timeout_ms: 60_000 };
    event(Harness::ClaudeCode, "main", None, waits)
}

/// Lets the second run go on, and returns when its result is saved.
fn second_ends(p: &Pair) -> impl FnOnce() + 'static {
    let (gate, scratch) = (p.file(".run.2"), p.f.service.scratch.clone());
    move || {
        if fs::remove_file(gate).is_err() {
            return;
        }
        let open =
            "SELECT 1 FROM meta WHERE key LIKE 'reruns:%' AND value LIKE '%\"pending\":true%'
             UNION ALL SELECT 1 FROM runs WHERE ended_at IS NULL";
        wait(|| {
            !writer::snapshot(&scratch, StoreKind::Main, |tx| tx.prepare(open)?.exists([])).unwrap()
        });
    }
}

const KINDS: [&str; 4] = ["natural", "ends in look", "ends in claim", "runs"];

/// `kind`: where the second run of the failure ends. `path`: what comes after
/// the wait that answered "pending".
fn one(kind: usize, path: usize) -> usize {
    SECOND.set(kind > 0);
    let p = Pair::decoding(|| ());
    if kind > 0 {
        fs::write(p.file(".run.2"), "").unwrap();
    }
    before_look(2, p.lands());
    DEFERRED.take();
    let at_stop = count(p.ends().unwrap());
    let ended = DEFERRED.take();
    if kind > 0 {
        let runs = p.file(".run.n");
        wait(|| fs::read(&runs).is_ok_and(|n| n.len() > 1));
    }
    match kind {
        1 => BEFORE_STORE.set(Some(Box::new(second_ends(&p)))),
        2 => Step::before_idle_check(second_ends(&p)),
        _ => (),
    }
    let waits = new_wait();
    let from = Instant::now();
    let first = call(&p.f, &p.id, waits.clone());
    BEFORE_STORE.take();
    let why = DEFERRED.take();
    let late = matches!(first, Ok(Reply::Pending { .. }));
    let mut lines = vec![];
    let mut sum = at_stop;
    let mut old = None;
    let (long, short) = (Duration::from_secs(20), Duration::from_millis(1500));
    let held = if late { state(&p) } else { String::new() };
    if kind == 3 {
        second_ends(&p)();
    }
    let order = match (late, path % 4) {
        (false, _) | (_, 0) => "wptsn",
        (_, 1) => "ptsnw",
        (_, 2) => "tpsnw",
        _ => "swptn",
    };
    old.replace(first);
    for step in order.chars() {
        let limit = if sum == 0 { long } else { short };
        let ms = from.elapsed().as_millis();
        let (told, how) = match step {
            'w' => follow(&p, &waits, old.take().unwrap(), limit),
            'p' => (prompt(&p), String::new()),
            't' => (count(news(p.batch())), String::new()),
            's' => match p.ends() {
                Ok(text) => (count(text), String::new()),
                Err(e) => (0, format!("{e:?}")),
            },
            _ => {
                let waits = new_wait();
                let reply = call(&p.f, &p.id, waits.clone());
                follow(&p, &waits, reply, limit)
            }
        };
        sum += told;
        let name = match step {
            'w' => "the same wait",
            'p' => "prompt",
            't' => "tool batch",
            's' => "Stop",
            _ => "next wait",
        };
        lines.push(format!("    +{ms} ms {name}: told {told} {how}"));
    }
    let word = if late { "LATE" } else { "ONCE" };
    let kind = KINDS[kind];
    say(&format!(
        "{word} {kind} order {order} first Stop told {at_stop}, all {sum}, {ended:?}, wait {why:?}"
    ));
    if late || sum != 1 {
        say(&format!(
            "  at the pending answer\n{held}\n  then\n{}",
            lines.join("\n")
        ));
        say(&format!("  at the end\n{}", state(&p)));
    }
    p.silent();
    sum
}

/// Each in its own thread, so that no seam and no panic reaches the next.
fn all(kinds: std::ops::Range<usize>) {
    let n: usize = std::env::var("LATE_N").map_or(1, |n| n.parse().unwrap());
    let mut wrong = 0;
    for i in 0..n {
        for kind in kinds.clone() {
            let paths = if kind == 0 { i % 4..i % 4 + 1 } else { 0..4 };
            for path in paths {
                match thread::spawn(move || one(kind, path)).join() {
                    Ok(1) => (),
                    Ok(_) => wrong += 1,
                    Err(e) => {
                        wrong += 1;
                        let text = e
                            .downcast_ref::<String>()
                            .cloned()
                            .or_else(|| e.downcast_ref::<&str>().map(|s| (*s).to_owned()));
                        say(&format!("PANIC {} path {path}: {text:?}", KINDS[kind]));
                    }
                }
            }
        }
    }
    assert_eq!(wrong, 0);
}

#[test]
#[ignore = "requires paired Node executables"]
fn natural() {
    all(0..1);
}

#[test]
#[ignore = "requires paired Node executables"]
fn forced() {
    all(1..4);
}

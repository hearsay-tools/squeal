//! 032-578: `run` and `warmup` beside an owner whose work on this worktree ends at one exact
//! step. They wait for the next one, and it answers them.
use super::{
    leaving::{Owner, command_beside, send},
    *,
};

const REFRESH: u8 = 4;
const STATS: u8 = 7;
const REMOTE: u8 = 13;
const EXPLICIT: u8 = 15;
const REACHED: &str = r#"{"schemaVersion":1,"ok":true,"type":"remote-reach-now","requestId":"a","settled":true,"error":null,"outcome":{"kind":"done"}}"#;
const RUN: [&str; 4] = ["run", "--all", "--wait", "40000"];

fn repo() -> Repo {
    let r = Repo::new();
    let config =
        r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"coverage":{"enabled":false}}"#;
    fs::write(r.root.join("squeal.config.json"), config).unwrap();
    let test = "import t from 'node:test'; t('x', () => {});";
    fs::write(r.root.join("x.test.mjs"), test).unwrap();
    r
}

impl Owner {
    fn holds(&self, r: &Repo, phase: &str) -> String {
        let (server, id, registration) = (&self.token, &r.id, "c".repeat(32));
        format!(
            r#"{{"server":"{server}","roots":[{{"worktree":"{id}","phase":"{phase}","registration":"{registration}"}}]}}"#
        )
    }
    fn refuses(&self, tag: u8) {
        let (mut stream, asked) = self.asked();
        assert_eq!(asked, tag);
        let why = socket::Refusal::Unavailable as i64;
        send(&mut stream, &format!(r#"[1,"{}",false,{why}]"#, self.token));
    }
}

#[test]
fn a_run_waits_for_the_next_owner_when_this_one_ends() {
    type Part = fn(&mut Owner, &Repo);
    let parts: [(&str, Part); 6] = [
        ("inventory refused", |o, _| o.refuses(STATS)),
        ("inventory unanswered", |o, _| drop(o.asked())),
        ("retiring", |o, r| o.answers(STATS, &o.holds(r, "retiring"))),
        ("first request refused", |o, r| {
            o.answers(STATS, &o.holds(r, "active"));
            o.refuses(EXPLICIT);
        }),
        ("first request unanswered", |o, r| {
            o.answers(STATS, &o.holds(r, "active"));
            drop(o.asked());
        }),
        ("listing refused", |o, r| {
            o.answers(STATS, &o.holds(r, "active"));
            o.answers(
                EXPLICIT,
                &format!(r#"{{"registration":"{}"}}"#, "c".repeat(32)),
            );
            o.answers(REMOTE, REACHED);
            o.refuses(REFRESH);
        }),
    ];
    let failed = parts.into_iter().filter_map(|(name, part)| {
        let r = repo();
        let out = command_beside(&r, &RUN, |o| part(o, &r));
        let text = String::from_utf8(out.stdout).unwrap();
        (out.status.code() != Some(0) || !text.contains("completed at")).then_some((name, text))
    });
    assert_eq!(failed.collect::<Vec<_>>(), []);
}

#[test]
fn a_warmup_waits_for_the_next_owner_when_this_one_ends() {
    let r = repo();
    let out = command_beside(&r, &["warmup"], |o| {
        o.answers(STATS, &o.holds(&r, "retiring"));
        o.answers(STATS, &o.holds(&r, "active"));
        o.refuses(2);
    });
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(text.starts_with("Squeal daemon spawned"), "{text}");
}

/// The command still ends at its own deadline, and says what it met.
#[test]
fn an_owner_that_never_serves_is_named_at_the_deadline() {
    let r = repo();
    let start = Instant::now();
    let out = command_beside(&r, &["run", "--all", "--wait", "1500"], |o| {
        // It outlasts the command.
        while start.elapsed() < Duration::from_millis(2500) {
            let Ok((stream, _)) = o.listener.as_ref().unwrap().accept() else {
                std::thread::sleep(Duration::from_millis(1));
                continue;
            };
            stream.set_nonblocking(false).unwrap();
            if let Some((mut stream, STATS)) = o.request(stream) {
                let inventory = o.holds(&r, "retiring");
                send(
                    &mut stream,
                    &format!(r#"[1,"{}",true,{inventory}]"#, o.token),
                );
            }
        }
    });
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(3), "{text}");
    assert!(text.contains("No verdict: "), "{text}");
    let why = "the daemon is ending its work on this worktree; none served it for 1 s";
    assert!(text.contains(why), "{text}");
}

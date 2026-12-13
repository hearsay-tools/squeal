# 032-167: One-use progress across arrival

**Keep one trusted observer until first service admission [inferred].** A
Main row can prevent double redemption, not guarantee a hold or authenticate
the presenter. Never accept caller progress.

[Base a3ed059964](https://github.com/hearsay-tools/squeal/tree/a3ed059964a129b7185ba1fc6f1896bc4dfebb65),
TS 0.1.811 throughout. D/H = `rust/crates/squeal-{daemon,hooks}/src`.

## What survived [verified by experiment, Linux x64, rustc 1.100.1]

Separate processes, exclusive scratch owners, real Main jobs, RecordWait,
End, H Slow and TakeHold. Fixed synthetic event (Claude, entry 0, handoff 1,
wait 400 ms, one group initially open). No event sleeps.
The peer owns a real Ready socket with a refusing handler. Arrival, policy,
settings X/Y and group facts are injected, not engine evidence.

| Cut | Observed |
|---|---|
| Down at 100, a open, no endpoint | Both clocks started at 100. Marked a asked. Private still pending at 400 until 500. |
| Up at 400, a+b open | Request **b only**, by 500. Both paths spent one hold at 500. No actual request sent. |
| Bogus key, wrong settings, duplicate insertion at quota one | No hold or displacement. |
| Prompt then identical End, changed handoff alone, hour expiry with reap | Zero holds each. |
| Process exit after DELETE before commit | Row survived. Deliberate duplicate presentation could still win. |
| Exit after commit before effect | Zero holds. Replay missed even though still idle. |

## Integration cuts [inferred unless marked]

1. **D writer:** `issue(tx, VerifiedProgress) -> Ref`, `consume(tx, Ref, Expected) -> Progress`.
   Use bounded private `dev.*` Main metadata like `consumers/epoch.rs`,
   not a public slot, schema, key input or runner message ([D3](../spec.md)).
   Mint 128 random bits per event, persist only a digest of the reference.
   Bind clone/build, literal settings digest including environment, canonical
   root, exact hook/identity and policy digests, registration g, 133 epoch,
   confirmed wait and accepted handoff. Equal-ms identical End remains
   indistinguishable. No raw inputs. Reserve quota with RecordWait in one job.
   Example: 32 rows/clone, 512 KiB each including
   encoding, 1,024 names/256 KiB retained. Reject overflow. Bound reads before
   decoding. Reap expired entries on admission, invalidate on departure/rotation.
   Compare and rotate the reference atomically on progress changes. Only
   release it after confirmed commit. An interrupted reply strands capacity
   until cleanup. A missing reference never restarts the event.
2. **H:** owner-only export/import of unfinished Slow, including untried/failed/clean
   Git, asked, group and continuous Down origins. Freeze original start and
   host end. Require a proven same-boot monotonic timeline charging transit,
   not fresh `Instant` budgets or client timestamps. Reject uncertain clocks.
   Preserve 3 s handoff, 59 min group and 1 h outer limits. Up or running
   start resets only the 10 s Down interval.
   [153](wave-7-arrival.md) timing differences remain: `src/harness/shared/stop-slow.ts`
   asks before sampling Down; H `stop/slow.rs` starts Down first [read in source code].
3. **D service:** consume once under lifecycle exclusion after resolving local
   pins. Recheck writer inactivity, actual turn, handoff and `Prior::waits`.
   Reobserve 143/146 or fresh live evidence. Validate even Pending before
   retaining changes: D `service/hooks/drive/slow.rs:222` currently returns
   before `recheck` [read in source code]. Repeat guards in effect jobs.
   Combine terminal deletion and TakeHold transactionally where possible.
   External dispatch cannot be atomic with deletion.
   Win cancellation first. Never retry ambiguity, including lost issuance.
   No transfer after binding. Never persist pins, claims, writers, decisions
   or reports.

**Cost and open boundary [inferred].** Consuming and rotating per 250 ms poll requires a
write even unchanged. A stolen bearer can win first, including after sender
death. Prefer a trusted event child checkpointing only changed progress under
short ownership, releasing before Git/sleep, redeeming directly at first pinned
service over a live authenticated channel. Never route via caller. With a peer
already present, keep unbound state in service memory across root arrival,
not a retiring history book. Pin server, bind once, then use 127. Discard
progress on service death. No extra daemon. Authentication, clock proof, cancellation and
crash-gap policy remain open. Every private acquisition can invalidate unrelated
suspended output; 151 permits only one operation plus vote within 2 s
[D `launch/guard.rs`, `socket/pair/NOTES.md`, read in source code]. Neither
alternative establishes parity.

## Throwaway probe

From `rust/`, fresh target, Bash and GNU sed. Exposes fields only in a
temporary copy. Single consumer, fixed bounds, plaintext test key. Expected
hold counts: private 1, peer 1, aba/changed/expired/lost 0.

```bash
set -eu
export GIT_NO_REPLACE_OBJECTS=1
t=$(mktemp -d); t=$(realpath "$t")
~/.cargo/bin/cargo build --locked -j 2 -p squeal-daemon --lib
cp -R crates/squeal-hooks/src/stop "$t"
sed -i '/^pub struct Slow {/,/^}/s/^    /    pub /' "$t/stop/slow.rs"
sed '/^fn fixture/,/^}/d; /^#\[test\]/,$d' crates/squeal-daemon/tests/turn_epoch.rs >"$t/p.rs"
cat >>"$t/p.rs" <<'RS'
use squeal_hooks::{Event, Generation, MAX_POLL_MS, MAX_WAIT_MS};
mod stop;
use rusqlite::OptionalExtension;
use squeal_daemon::socket::*;
use std::io::Read;
use stop::{
    Daemon, Required, Slow,
    SlowAction::{Pending, TakeTurn},
    View,
};
struct Desk;
impl Handler for Desk {
    fn handle(&self, _: Request, _: Instant) -> Reply {
        Err(Refusal::Unavailable)
    }
}
fn main() {
    let mode = std::env::args().nth(1).unwrap();
    let path = std::env::args().nth(2).unwrap();
    let root = Path::new(&path);
    let issue = mode == "issue";
    let reference = if issue {
        String::new()
    } else {
        std::io::read_to_string(std::io::stdin().take(64)).unwrap()
    };
    let scratch = if issue { Scratch::initialize(root) } else { Scratch::open(root) }.unwrap();
    let absent =
        || assert_eq!(ping(&scratch, end()).unwrap_err().kind(), std::io::ErrorKind::NotFound);
    absent();
    let o = Owner::open(root, &mode[..1]);
    absent();
    let server = (mode == "peer").then(|| {
        let d =
            Server::bind(&o.scratch, o._guard.lifetime_file(), std::sync::Arc::new(Desk)).unwrap();
        d.ready();
        assert_eq!(ping(&o.scratch, end()).unwrap().lifecycle, Lifecycle::Ready);
        assert!(ServerGuard::acquire(&o.scratch).is_err());
        d
    });
    let k = Key::new(&o.root, "s", "main").unwrap();
    let c = if issue { o.register("s") } else { o.read(|tx| k.resolve(tx)).unwrap() };
    let mut p = o.enroll(&c);
    if issue {
        p = o.act(&p, &c, Action::RecordWait);
        p = o.act(&p, &c, idle());
    }
    if mode == "aba" {
        p = o.act(&p, &c, Action::Prompt);
        p = o.act(&p, &c, idle());
    }
    if mode == "changed" {
        let mut a = idle();
        if let Action::End { ref mut idle, .. } = a {
            idle.handoff_ms = Some(2);
        }
        p = o.act(&p, &c, a);
    }
    let mut r = Required { tests: &["a", "b"], open_tests: &["a"], ..Default::default() };
    let mut v = View {
        turn: p.turn(),
        idle: true,
        handoff_ms: Some(1),
        daemon: Daemon::Down,
        ..Default::default()
    };
    let mut s = Slow::begin(Harness::ClaudeCode, 0, p.turn(), 400., &r).unwrap();
    if issue {
        assert!(matches!(s.poll(100, &v, &r), Pending(_)));
        assert_eq!(s.handoff, Some(1));
        assert!(s.fits(1, 1));
    }
    let stamp = o.stamp(&c);
    let effect = stamp.clone();
    let crash = mode == "crash";
    let settings = if mode == "wrong" { "Y" } else { "X" };
    let now = if mode == "expired" { 3600000 } else { 400 };
    let got = o.write(move |tx| {
        let c = k.resolve(tx)?.unwrap();
        assert!(stamp.current(tx)? && c.read(tx,consumers::Slot::StopWait)?.waits(c.harness(tx)?));
        if c.turn(tx)?.idle.and_then(|i|i.handoff_at)!=Some(1){return Ok(None)}
        let epoch: String = tx.query_row("SELECT value FROM meta WHERE key=?",
            [format!("dev.consumer-turn:{}",k.identity().worktree_id)], |r| r.get(0))?;
        let tag = format!("{epoch}|1|{settings}|");
        let count = "SELECT count(*) FROM meta WHERE key GLOB 'dev.event:*'";
        if issue {
            let val = format!("{tag}{} {} {}", s.waiting_since.unwrap(),
                s.down_since.unwrap(), s.asked.iter().next().unwrap());
            let insert = format!("INSERT INTO meta SELECT 'dev.event:'||hex(randomblob(16)),? WHERE ({count})=0 RETURNING key");
            let id = tx.query_row(&insert,[&val],|r|r.get(0))?;
            assert_eq!(tx.execute(&insert.replace(" RETURNING key",""),[&val])?,0);
            return Ok(Some(id))
        }
        if now>=3600000 {
            assert_eq!(tx.execute("DELETE FROM meta WHERE key GLOB 'dev.event:*'",[])?,1);
            return Ok(None)
        }
        let value = tx.query_row("DELETE FROM meta WHERE key GLOB 'dev.event:*' AND key=?1
            AND substr(value,1,length(?2))=?2 RETURNING value",
            [reference.trim_end_matches('\n'),&tag],|r|r.get::<_,String>(0)).optional()?;
        if crash && value.is_some(){std::process::exit(19)}
        Ok(value.map(|x|x[tag.len()..].to_string()))
    });
    if mode == "lost" && got.is_some() {
        std::process::exit(20)
    }
    if !issue && let Some(data) = got.as_ref() {
        let mut s = Slow::begin(Harness::ClaudeCode, 0, p.turn(), 400., &r).unwrap();
        let mut x = data.split_whitespace();
        s.handoff = Some(1);
        s.waiting_since = x.next().unwrap().parse().ok();
        s.down_since = x.next().unwrap().parse().ok();
        s.asked.insert(x.next().unwrap().into());
        assert_eq!(s.down_since, Some(100));
        if server.is_some() {
            v.endpoint = true;
            v.daemon = Daemon::Up;
            r.open_tests = r.tests;
            assert_eq!(
                s.poll(400, &v, &r),
                stop::SlowAction::Request { groups: vec!["b"], by_ms: 500 }
            );
        } else {
            assert!(matches!(s.poll(400,&v,&r),Pending(q) if q.by_ms==500))
        }
        assert!(matches!(s.poll(500,&v,&r),TakeTurn(h) if h.waited_ms==Some(400.)));
        o.book
            .immediate(
                &p,
                &c,
                Action::TakeHold { holds: 0, handoff_ms: 1, revision: 0 },
                end(),
                move |tx| effect.current(tx),
            )
            .unwrap();
    }
    let holds = o.read(|tx| Ok(c.turn(tx)?.holds));
    server.map(Server::close).transpose().unwrap();
    o.writers.close().unwrap();
    drop(o._guard);
    if issue { println!("{}", got.unwrap()) } else { println!("{}:{holds}", got.is_some()) }
}
RS
args=()
for d in target/debug/build/*/*/out;do args+=(-L "$d");done
for n in rusqlite squeal_{json,keys,hooks,daemon,store};do args+=(--extern "$n");done
~/.cargo/bin/rustc --edition=2024 -Adead_code -Aunused_imports "${args[@]}" "$t/p.rs" -o "$t/p"
for m in private peer aba changed expired lost; do
  dir=$t/$m; mkdir -m700 "$dir"; (umask 077; exec git init -q "$dir")
  ref=$("$t/p" issue "$dir")
  run(){ "$t/p" "$1" "$dir" <<<"$ref"; }
  test "$("$t/p" private "$dir" <<<bogus)" = false:0
  test "$(run wrong)" = false:0
  if run crash; then exit 1; else test $? = 19; fi
  case $m in
    lost) if run lost; then exit 1; else test $? = 20; fi; n=0;;
    aba|changed|expired) test "$(run "$m")" = false:0; n=0;;
    *) test "$(run "$m")" = true:1; n=1;;
  esac
  test "$(run private)" = false:$n
  echo "$m: $n"
done
```

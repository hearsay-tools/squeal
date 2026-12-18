# Wave 10d-A review: 032-324 through 032-327

**Verdict: FAIL** `b373bc6f411007756a6122091e5102bc31de486e` (`cand/032w10d-a`).
One proven blocker, no should-fix items, no nits. The successful-start fixture
accepts a watchdog exit after native prepare. This is a false pass in the test,
not evidence that the daemon failed to register.

## Verification

Clean Linux checkout, before writing this review:

```text
export GIT_NO_REPLACE_OBJECTS=1 PATH="$HOME/.cargo/bin:$PATH"
git rev-parse HEAD
b373bc6f411007756a6122091e5102bc31de486e
git diff --check ca17ee71af..HEAD                          # no output
git status --short                                      # no output
pnpm install --frozen-lockfile                          # Done in 169ms using pnpm v12.15.0
pnpm run lint                                           # Checked 5519 files in 2s. No fixes applied. 3 warnings, 2 infos
pnpm run typecheck                                      # tsrs --fast --noEmit, exit 0
```

No `pnpm run build` per the wave's explicit prohibition. Bundle regeneration
unverified. No TypeScript source or bundle diff. `squeal checks` listed the
default Vitest group, not Cargo. Twice, from the root:

```sh
~/.codex/plugins/data/squeal-hearsay/bin/squeal status --wait 60000 $(git diff --name-only ca17ee71af..HEAD -- rust)
```

`Revision: 0`, `No verdict: Tests not listed: remote dormant`. No affected
pass claimed. No local full suite. Focused `cargo test` and trace commands below
ran under `~/.codex/plugins/data/squeal-hearsay/bin/squeal hold --` from the
checkout, with the following working directory and environment:

```sh
cd rust
rustc -V  # rustc 1.100.1 (20ddd0171 2026-11-25)
cargo fmt --check  # exit 0
cargo tree --locked -p squeal-cli --offline | grep -E 'squeal-(daemon|engine)|openssl|native-tls|tokio|rustls'
# rustls v0.23.49 and its pki-types, webpki and pemfile entries only
git diff --stat ca17ee71af..HEAD -- Cargo.lock Cargo.toml 'crates/*/Cargo.toml'  # empty
export CARGO_PROFILE_TEST_DEBUG=0
export SQUEAL_NODE="$HOME/.nvm/versions/node/v26.13.0/bin/node"
export SQUEAL_PEER_NODE="$HOME/.nvm/versions/node/v22.19.0/bin/node"
d() { cargo test --locked --offline -j 2 -p squeal-daemon --features daemon-allocator "$@"; }
d --test hook_process --no-run  # Finished test profile in 1m 22s
d --test hook_process -- --include-ignored fixture::start::  # 2 passed; 0 failed
d --test socket_owner  # 1 passed; 0 failed, including the umask 002 child
d --lib --test store_and_engine -- --include-ignored writer::database::tests::recovery:: writer::recovery:: cleanup_failures_keep_site remote_retirement:: proven_coverage
# lib: 8 passed; 0 failed. store_and_engine: 2 passed; 0 failed.
cargo test --locked --offline -j 2 -p squeal-cli --test cli -- remote::pools::
# 19 passed; 0 failed
strace -f -o "$TMPDIR/owner.trace" -e trace=renameat2,bind,chmod,listen,unlink,connect target/debug/build/squeal-daemon/*/out/socket_owner-????????????????
# 1 passed. Both publications: chmod(stage, 0600) = 0 before renameat2(..., RENAME_NOREPLACE) = 0.
strace -f -s 140 -o "$TMPDIR/poll2.trace" -e trace=poll,recvfrom,setsockopt -e inject=poll:delay_enter=150ms target/debug/build/squeal-cli/*/out/cli-???????????????? --exact remote::pools::daemon_sleep_waits_for_delayed_reply
# 1 passed. revents=POLLIN|POLLHUP, then recvfrom(3, ..., 4096, 0, NULL, NULL) = 97.
```

Linux collision check, separate from the candidate's live/stale test:

```sh
python3 - <<'PY'
import ctypes as c, errno, os, socket, tempfile
with tempfile.TemporaryDirectory(dir='/tmp') as d, socket.socket(socket.AF_UNIX) as live, socket.socket(socket.AF_UNIX) as stage, socket.socket(socket.AF_UNIX) as client:
    dest, src = (os.fsencode(d+'/'+n) for n in ('live','stage'))
    for s,path in [(stage,src),(live,dest)]:
        s.bind(path); os.chmod(path,0o600); s.listen()
    ino = os.stat(dest).st_ino
    assert c.CDLL(None,use_errno=True).renameat2(-100,src,-100,dest,1)==-1 and c.get_errno()==errno.EEXIST
    assert os.stat(dest).st_ino == ino
    client.connect(dest); live.settimeout(1); live.accept()[0].close()
    print('EEXIST, unchanged destination inode, original listener accepted')
PY
# EEXIST, unchanged destination inode, original listener accepted
```

CI: `gh run list --commit b373bc6f411007756a6122091e5102bc31de486e --json databaseId,name,status,conclusion,attempt`
and `gh run view <id> --json jobs`. Attempt 1: Private material 50252890352
and Rust parity 50252890375 passed, including both Node orders. Rust 50252891128:
Ubuntu x64, ARM and macOS 26 passed, including allocator Clippy.
`gh run view 50252891128 --job 154992330224 --log` confirmed `ok` on macOS
for the socket-owner parent and child, unsafe socket refusal, paired rollback
readers, original pool ownership case and all seven new daemon sleep cases.
No TypeScript CI listed. Step 6c: no paired benchmark dispatched for this
candidate per coordinator. No performance claim.

Worker evidence relayed by the coordinator, not independent full-candidate
repeats: 032-324 bare 562/2,000 failures to 0/2,000, both refusal cases 50
per order each. 032-325 launch 25 per order and socket owner 50/50. 032-326
three cases 25 per order serial plus five parallel per order, tampered key
rejected. 032-327 400/400 targeted repeats. These do not cover B1.

## Blockers

### B1 (proven, 032-325): a successful prepare is not a completed hook

`rust/crates/squeal-daemon/src/bin/squeal_dev/hook/provider.rs:139-151`
sends `silent` or `prepared` **before** returning to
`src/invocation/exchange.rs:124-144`. Even the silent branch still has to
check the deadline. The watchdog stays armed until the invocation returns
(`src/invocation/watchdog.rs:40-51`). Its `_exit(0)` skips that return.
`tests/hook_process/history/start.rs:108-114` accepts the two datagrams
already in the queue. An active registration and the correct PID can both
be real while the watchdog killed this invocation. `tests/hook_process.rs:92-102`
then treats the silent exit as a successful start. This violates the explicit
no-masked-watchdog guard. The new forced-expiry test covers only an earlier
cut, before registration.

Reproduction on the unmodified binary, from `rust/` with the exports above.
Attach only to the fixture's hook threads, not the daemon or Node. Delay the
return from an already successful datagram write. Check which write was
marked `DELAYED`; the ordinal is relative to attachment. Read the Rust test
summary, not the tracer exit status.

```sh
for N in 1 2; do
  N=$N ~/.codex/plugins/data/squeal-hearsay/bin/squeal hold -- python3 - <<'PY' | cat
import glob,os,subprocess,time
from pathlib import Path
exe,=glob.glob('target/debug/build/squeal-daemon/*/out/hook_process-????????????????')
p=subprocess.Popen([exe,'--ignored','--exact','fixture::hook_owner_reports_commit_before_visibility_and_final_drain'])
while p.poll() is None:
 for f in Path(f'/proc/{p.pid}/task').glob('*/children'):
  try:
   for tid in f.read_text().split():
    if b'--scratch-probe=1' not in Path(f'/proc/{tid}/cmdline').read_bytes(): continue
    ts = list(Path(f'/proc/{tid}/task').iterdir())
    if len(ts) < 3: continue
    time.sleep(.015)
    print('Hook PID',tid,flush=True)
    os.execlp('strace','strace','-tt','-s','110','-e','trace=write,exit_group','-e','inject=write:delay_exit=2300ms:when='+os.environ['N'],'-p',','.join(t.name for t in ts),'-o',os.environ['TMPDIR']+'/proof'+os.environ['N'])
  except (FileNotFoundError,ProcessLookupError): pass
 time.sleep(.0005)
PY
  cat "$TMPDIR/proof$N"
done
```

- Control `N=1`: delayed `joined`, watchdog `exit_group(0)`. Ready and
  active, but correctly failed at `fixture.rs:165` with `without matching native success`.
- `N=2`: thread 1378852 wrote `joined` at 100.872468 ms and `silent` at
  101.07475 ms (`= 18 (DELAYED)`). Thread **1378854** called `exit_group(0)`
  at about 2,000 ms, before the hook thread resumed. **`test result: ok. 1 passed; 0 failed`**
  in 2.59 s. Also reproduced in 2.57 s. An undelayed control passed in 0.88 s.
  No changes to the clock, the daemon, the replies or any test assertion.

**Repair:** keep the join and prepare diagnostics. Require a distinct final
completion from the same probe after `invocation::stdio` returns and its timer
has been disarmed, within the original deadline. Prefer a final native decision
that distinguishes `Miss` from intentional silence or output. Preserve deliberate
broken-output cases. Reject missing, late or mismatched completion even with
Ready and active Stats. Add a negative control for expiry after the second
message. Do not retry the hook, Register or any vote.

## Should-fix

None.

## Nits

None.

## What fits

- **WAL:** `writer/database.rs` returns from the successful pin arm, so neither
  callback nor COMMIT errors enter recovery. Only an exact extended 261 from
  connect, deferred BEGIN or validation qualifies. The match drops the failed
  transaction and connection before sleeping 1/2/4/8 ms, capped at 8 ms per
  wait and 50 ms from entry or the earlier caller deadline. Admission is
  checked before `FnOnce`; timeouts name store, stage, code, attempts, elapsed
  and budget. Bare `snapshot` stays single-shot. Journal seed and shared reads
  and `Repo::read` use a 5 s caller budget. Writer rollback discard is unchanged.
  The 1,000 paired rounds check absence of the partial write and exactly one
  callback per reader. Injected expiry and callback 261, actual exclusive lock
  5, incompatible schema and subsequent journal sync distinguish the branches.
- **Socket:** `socket/owner.rs:29-76` keeps the lifetime lock, live `AddrInUse`
  probe, `ECONNREFUSED` plus inode check for stale removal, and validated
  0700 parent. Both names must fit below 104 bytes. No umask mutation. An
  intervening publisher wins, not an overwrite: locked rustix 1.1.6 maps
  `NOREPLACE` on Apple to `RENAME_EXCL` (`backend/libc/fs/types.rs:549-550`),
  passed to `renameatx_np` with no flags-dropping fallback (`syscalls.rs:594-623`).
  The older verify/unlink pair is not atomic against an external pathname swap.
  It relies on lifetime exclusion and `scratch/NOTES.md`'s explicit exclusion
  of concurrent external replacement. No new unlink of the final name on a
  publication collision. Unsafe mode and replacement-on-close controls remain.
- **START/CLEAN:** aside from B1, launch count, PID, executable, clone,
  incarnation, joined registration and the single active expected root are
  checked without a second Register. Stats keeps the integer total and adds
  `ownerTemp`, `historyFence` and `consumerExpiry` counts and last categories.
  Temp cleanup exposes only a bit, not an underlying errno. Ignored expiry
  contention remains ignored. No raw error payloads enter Stats.
- **CODE:** `remote_results.rs` checks the live observation for one commit,
  zero drops and the corresponding version-4 key on disk before retirement.
  Exact key, inflated `repo.mjs`, nonempty part, clean exit and empty off-case
  assertions remain. `remote_retirement.rs` gates first Pending after BeforePoll,
  then separately holds Code until both sidecar and fence queue. This matches
  `registration/NOTES.md`: a stop can discard unsubmitted optional work, but
  accepted work is fenced before release. A fence alone does not prove success.
- **POOL:** one 2 s deadline per exchange covers connect, partial writes and
  fragmented reads. Only connect NotFound/ConnectionRefused returns `Ok(None)`.
  Poll readiness returns to I/O, including HUP. Post-connect error, timeout,
  truncated line, malformed ownership and loss during status polling fail
  without provider replay. Explicit non-ownership remains distinct. No socket
  timeout setters. `test/contracts/cli/pool-cases.ts` checks untracked sleep,
  not these transport diagnostics. The existing busy/slept/none test remains.
  Workspace `unsafe_code = "deny"` stays; the one new allowance is local to
  the documented `poll` call. No manifest, lock, workflow or golden edits.

## Inputs for Wave 10d-B

Repair B1 and independently re-review the new SHA first. Repeat both late
cuts and the early expiry, launch/wake and single-owner controls in both Node
orders. Preserve the 2 s hook deadline, separate 10 s observation bound and
original incarnation. For 032-328 through 032-330 isolate lifetime, wire,
launch and peer timing at their actual gates. Keep contention, rejection,
expiry and the 500 ms boundary observable. Do not extend production clocks,
weaken concurrency or normalize the 032-331 goldens. Keep 032-332/333 process
and HUP cases separate from the POOL transport. Check macOS attempt 1 on
the replacement candidate and record the step 6c comparison or its disposition.

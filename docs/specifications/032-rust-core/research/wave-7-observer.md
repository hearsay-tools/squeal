# 032-183: Authenticate Slow before the owner can change

**Register the verifier with RecordWait, not on arrival [inferred].**
`launch/guard.rs` takes lifetime nonblocking [read in source code]. After
release the service can win before the child checkpoints. A Ready greeting
already comes too late. Even checkpointing every changed poll misses a Git
result obtained outside ownership. Restarting Slow forgets spent requests and
can lose the hold ([153](wave-7-arrival.md)).

[Tree 6c567d4d0d](https://github.com/hearsay-tools/squeal/tree/6c567d4d0da020494bf56eab3dd82f52328d9b3a)
throughout. Paths under `rust/crates/squeal-daemon/src/`.

## Why a second proof? [inferred]

With only `H(a)` in Main, disclosing `a` before durable consumption gives anyone
retaining that packet a reusable credential after rollback. A signature on a
fresh challenge and the exact payload avoids disclosure but needs a verified
signing implementation. `../Cargo.toml`, `../../../Cargo.lock` and
`launch/guard.rs` show `sha2`, OS randomness and no signing dependency [read in source code].
Use two independent random 32-byte secrets a and b, storing only
SHA-256 commitments H(a) and H(b). This is not a signature. Require trusted
matching binaries, private direct clone transport and intact scratch files
(`scratch/NOTES.md`). No defense against hostile same-uid code reading memory,
intercepting traffic or rewriting Main.

## Proposed private cuts [inferred]

1. **Producer.** Dedicated trusted dev entry captures both clocks before input.
   One event, independent watchdog, observe cancellation/EOF, reap. Not 151
   (`socket/pair/NOTES.md`: 2 s total, no Pending). Accept no progress, keys or
   digests from the caller. Never backdate from its clock. Under proven absence
   and exclusive lifetime, `record_wait_issue(tx,binding,H(a),H(b))` in **one**
   Main job, not the read-only check callback. Bind clone/build, exact settings
   including env, root, hook/identity, policy, generation, durable turn, boot,
   clock origin and expiry. Store hashes, never raw inputs. Private `dev.*` meta
   only, 32 fixed slots ≤1 KiB each, reap expired or departed entries at issue,
   reject excess. No D3 schema, shared encoding, key input or runner wire
   change. Never register a client key via tag 12. No ordinary Prepare may
   resume or restart this observer by presenting a registration-wide wait stamp.

2. **Observer.** Keep unfinished `../../squeal-hooks/src/stop/slow.rs` state
   locally. Retain tentative changes only after movement and authority checks
   (`service/hooks/drive/slow.rs`, `hook_presence/history.rs`). Separate short
   observations from sleep/Git. Drain before release. If lifetime is busy before
   any operation, await positive service identification within budget, not
   permission to write. A timeout is not Down. Ordinary guard acquisition
   invalidates unrelated suspended output (`launch/witness.rs`), even without
   poll writes. For private terminal work consume the slot with the guarded
   effect. Suspend only that exact book for output (142).

3. **First contact.** Two bounded private calls on the existing socket
   (`socket/{client,desk}.rs`), same pinned Ready incarnation, one 2 s deadline
   within original expiry. `burn(a,settings,hook,D)` verifies binding and
   atomically deletes the matching event by H(a). Only after confirmed commit
   retain `(H(b),D,binding,settings,hook)` under a fresh 256-bit challenge N in
   server RAM and return `(N,D)`. D hashes a domain-separated, length-framed
   transcript including binding, server and progress P. Child verifies echo
   against its own frozen transcript before sending `finish(N,b,P)`. Atomically
   pop once, verify both hashes, expiry and binding before using P. Limit 32
   challenges, 256 KiB per frame. Expire unfinished challenges at that same
   deadline. Release lane and all per-call locks before waiting. Never persist
   secrets or log packets. A leaked opening after rollback can burn capacity but
   cannot complete. After commit no new challenge can issue. Death,
   cancellation, timeout or ambiguity can cost a delegated hold. Never retry,
   infer rollback or restore from disk.

4. **Resume.** P includes optional accepted handoff, Git untried/failed/HEAD,
   asked names (1,024 and 256 KiB retained, reject overflow), group and
   continuous Down origins. Check Linux boot ID and time namespace, charge
   transit using shared monotonic ticks from entry, reject reversal or
   uncertainty. Re-anchor the local clock at entry epoch plus measured elapsed
   time, not packet receipt wall time. Preserve 3 s handoff, 10 s Down, 59 min
   group and hour outer bounds (`drive/step.rs` under `service/hooks`). No
   portable clock proof yet. `settlement/turn.rs` advances neither g nor epoch
   on End [read in source code]. Mint separate scratch nonce on every handoff
   End, preserve on Trim, clear on removal like `consumers/leaving.rs`. Exclude
   older writers via new scratch marker. Capture the nonce alongside the first
   accepted handoff. Check it again at admission, through subsequent polls and
   in the effect job. Do not require a handoff at RecordWait.

5. **Peer already present:** pin server immediately. RecordWait and create
   progress there, never via a client verifier or retiring history book.
   Transfer into that same table without another RecordWait. Keep the unbound
   table separate from engine retirement, bounded as above, with the original
   host expiry. Rotate opaque poll handles, sleep outside lanes. At engine or
   terminal history admission resolve local pins under exclusion, compare
   `consumers/comparison.rs` priors, actual turn, handoff and policy, require
   quiescence. Reobserve under `service/hooks/call.rs`, map to local turn, win
   cancellation before dispatch, repeat guards at TakeHold. Bind once into 127.
   Never transfer decisions, reports or receipts. Server loss discards unbound
   state too.

**Open [inferred].** Prove the direct channel and original entry clock on both
platforms before integration. Distinguish cancellation before finish from a lost
reply after dispatch. Guard churn and lost holds still need D15 review. The
model establishes neither availability nor a shipping protocol.

## Throwaway model [verified by experiment]

Linux x64, Python 3.12.3, SQLite 3.45.1. Independent processes, synthetic SQLite
rows and Unix packet pair, not the framed clone stream. Every late lock attempt
returned `BlockingIOError`. Duplicate finish always failed. The payload stands
for g, epoch, handoff ms, asked name, deadline and nonce. The model starts with
an accepted handoff. Boot mismatch is injected. No Rust execution, engine,
reboot, adversarial channel or parity proof.

| `python3` stdin case | Exit, replayable opening |
|---|---|
| intact | 21, 0 |
| forged opener | 10, 1 |
| exit before / after delete commit | 11, 1 / 12, 0 |
| fake proof, swapped asked name, identical ms with new mark, lost challenge, wrong boot, expired in transit | each 20, 0 |

```python
import fcntl, hashlib, os, socket, sqlite3, tempfile, time
R = lambda: os.urandom(32)
H = lambda x: hashlib.sha256(x).digest()
def clock():
    with open('/proc/sys/kernel/random/boot_id') as f:
        return f.read(), os.readlink('/proc/self/ns/time'), time.monotonic_ns()

def run(d,mode):
    def own():
        f=open(d+'/lock','a')
        fcntl.flock(f,fcntl.LOCK_EX|fcntl.LOCK_NB)
        return f
    def db(): return sqlite3.connect(d+'/'+mode)
    t=clock()
    u,v=socket.socketpair(type=socket.SOCK_SEQPACKET)
    u.settimeout(2); v.settimeout(2)
    pid=os.fork()
    if not pid:
        u.close(); assert v.recv(1)==b'!'
        with own():
            v.sendall(b'!')
            start=v.recv(64); x,digest=start[:32],start[32:]
            c=db()
            row=c.execute('delete from event where x=? returning y,mark',(H(x),)).fetchone()
            if not row: os._exit(10)
            if mode=='before': os._exit(11)
            c.commit()
            if mode=='after': os._exit(12)
            n=R(); pending={n:(row[0],digest)}
            v.sendall(n+digest)
            msg=v.recv(256)
            if mode=='restart': pending.clear()
            mark=R() if mode=='aba' else row[1]
            now=clock()
            if mode=='boot': now=('other',*now[1:])
            elapsed=now[2]-t[2]
            limit=1_000_000 if mode=='expired' else 2_000_000_000
            def finish():
                b,p=msg[32:64],msg[64:]
                proof=pending.pop(msg[:32],None)==(H(b),H(p))
                return proof and p[-32:]==mark and now[:2]==t[:2] and 0<=elapsed<limit
            ok=finish(); assert not finish()
            os._exit(20+ok)
    v.close()
    with own():
        a,b,mark=R(),R(),R()
        p=b'g:3:100:a:500'+mark
        c=db()
        c.execute('create table event(x,y,mark)')
        c.execute('insert into event values(?,?,?)',(H(a),H(b),mark))
        c.commit(); c.close()
    u.sendall(b'!')
    assert u.recv(1)==b'!'
    try: own(); assert False
    except BlockingIOError: pass
    u.sendall((R() if mode=='forge' else a)+H(p))
    challenge=u.recv(64)
    if challenge:
        assert challenge[32:]==H(p)
        if mode=='expired': time.sleep(.003)
        body=p.replace(b'a:',b'b:') if mode=='swap' else p
        u.sendall(challenge[:32]+(R() if mode=='fake' else b)+body)
    u.close()
    code=os.waitstatus_to_exitcode(os.waitpid(pid,0)[1])
    with own():
        c=db(); left=c.execute('delete from event where x=?',(H(a),)).rowcount
        c.rollback(); c.close()
    return code,left

with tempfile.TemporaryDirectory() as d:
    for mode in 'ok forge before after fake swap aba restart boot expired'.split():
        print(mode,run(d,mode))
```

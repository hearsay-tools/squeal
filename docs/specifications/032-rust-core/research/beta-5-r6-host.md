# R6 local host capacity (032-357), 2026-12-21

Researcher, source only. No builds, probes or tests were run. Baselines: TS `squeal--v0.1.812`; Rust worktree HEAD `4098dbc88a`; bundled SQLite 3.55.0 (`libsqlite3-sys` 0.41.0, the only SQLite in `rust/Cargo.lock`). Remote routing belongs to 032-358. This file defines only the local pool and the API that routing calls.

**Recommendation.** Port the TS lock-file pool as a per-clone **host agent**: one thread per daemon process. It owns all host I/O and publishes one TS-format mark per registered worktree. The clone's existing in-process `Capacity` stays the only thing an owner step touches. It gains an in-memory host term: offers consume permits the agent already holds for that root. No I/O, lock or wait crosses a step. Keep TS's three CPU-source states exactly, including no CPU gate without a process-tree source (macOS).

## Answers

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | What exists in Rust | The daemon has an in-process pool only. `service/mod.rs:34-72` builds `Capacity::new(cpus-1, 32)` and reads no user config. It writes no marks and takes no `pool.<i>.lock`. It has no CPU gate, ceiling, floor, cross-process share, tail shrink, quiet demand or lint permit. | read in source code |
| 2 | Files that must coexist | Directory, permits, marks and exec gate are exact TS formats (section A). | read in source code |
| 3 | SQLite lock semantics in one process | Connections in one process share SQLite's per-inode lock table, and a close is deferred while that inode holds locks. One clone can hold permits for several roots. Opening a permit file with anything other than SQLite drops every lock the process holds on it. | read in source code (sqlite3.c 43108-43135, 44275-44281, 65313-65320) |
| 4 | Non-SQLite I/O hazard today | None found. Lock files get only `lstat` or SQLite opens. Plain `std::fs` reads touch mark files only. | read in source code |
| 5 | macOS / no CPU source | Three states, distinct in TS code and in the spec text (section B). | read in source code |
| 6 | Stable id, CPU attribution, sibling demand | Use one mark per worktree id. Split the clone's one measured CPU across roots by workers. Merge siblings' demand from memory, not from disk (section C). | inferred from source |
| 7 | Reusable Rust | `squeal-presence` (slot dir, `permit_free`, immutable `read_record`); `squeal-ps` (`background_ceiling`, `default_host_slots`, capacity config, `measure`, host `cpu_time`); CLI ports of `fairShares` and `takePermit`, which must move out of the CLI first. | read in source code |
| 8 | Seams missing | Ask lacks the TS pool kind. No worktree id or project at `register()`. `Permit::back` has no host term. Analysis permits have no owner (section D). | read in source code |

## A. Exact compatibility surface (TS 0.1.812)

- **Directory.** `slowSlotDir`: `$XDG_RUNTIME_DIR/squeal` when absolute, else `/tmp/squeal-<uid>`. Mode 0700, owned by the uid, checked on each acquire (`pool.ts` `#prepareDir`). Rust: `squeal-presence/src/host/slot.rs:90`. Coordinator correction: use the worktree environment (032 D14), not that of the clone launcher. Group the shared agent's file operations by resolved pool directory.
- **Permits.** `pool.<i>.lock`, `0 <= i < hostSlots`, taken lowest index first (`pool.ts` `#take`). Taking one: open read-write, create, `busy_timeout 0`, `PRAGMA locking_mode=EXCLUSIVE`, `BEGIN EXCLUSIVE`, then BUSY/LOCKED means held. Write `holder(pid, worktree_id, since)` with `since` in epoch ms. `COMMIT`. Keep the connection open (`slot.ts:243-272`). The OS releases it on any death, and no pid is read back, so pid reuse cannot keep a dead holder's permit. Rust copy: `squeal-cli/src/hold/permit/mod.rs:36-56`.
- **Taking more to count what is free.** Take up to `count + reserve` permits, where reserve is the older waiters' unmet shares, then close the excess at once.
- **Marks.** `pool.mark.<sha256(id)[:16]>`, written to the fixed `<path>.tmp` then renamed. JSON `{"v":1,id,want,grant,since,project:null|{id,slots},slow?:true,least?:n>1,cores?:round2,background}` (`marks.ts:85-103`). A mark is fresh while wall-clock now − mtime < 30 s. Readers skip `.tmp` files and their own id, and count `pool.mark.exec.*` (030 D5) and TS runner-host marks (`runner-host:<root>`, `remote/admission.ts` `machinePool`). The bundled TS runner-host (`squeal-remote/src/connect/paths.rs:48-68`) writes runner-host marks whenever a remote destination is this machine.
- **Clocks.** `since` and freshness use the wall clock (`Date.now`, mtime). Rust's monotonic turn clock must not leak into marks.
- **Cadence.** Refresh the mark every 10 s while active (`MARK_REFRESH_MS`). Re-read the host window when ≥1 s old; a window ≥30 s old counts nothing. A waiter looks again ≤2 s after a refusal (`CAPACITY_RECHECK_MS`) and when its own tier ends. Quiet demand is rewritten at most every 5 s. A waiter is forgotten 30 s after its last look.
- **Settings.** User `config.json` `capacity.hostSlots` (default CPUs−1, ≥1), `capacity.backgroundShare` (0..1, default 0.75; ceiling `round(share×cpus, 2)`), and `capacity.projects[<repository root>].slots`. All are read at start only (C10). Reusable readers: `squeal-ps/src/model/host.rs:240-260`, `status_at/estimate/pool.rs:140-152`.

## B. Three CPU-source states (D15: keep TS code behaviour)

In `pool.ts` the constructor builds the tree first and the host only if the tree exists (`createTreeCpu` and `createHostCpu` read Linux `/proc` only, `ps/proc.ts:45-75`). The two specs agree with the code and describe two different states. 011 C10 says that without a tree "it counts processes only". 021 D18 says that when host busy cannot be read, "the fresh marks' cores count". I found no contract clash.

| State | Where | Backlog gate | Checkpoint gate | Mark `cores` | Edit (`running`) | Ceiling log |
|---|---|---|---|---|---|---|
| Tree and host | Linux | max(marks' cores + own, host beyond tree + own) < ceiling; floor | marks' cores < slots, or grants < slots/2 | measured, else 1 per worker | writes a CPU mark | one line per episode |
| Tree, no host | Linux without `/proc/stat` | marks' cores + own < ceiling; floor | same as above | measured | writes a CPU mark | none (`#hostRead` false); refusal still `ceiling` |
| No tree | macOS; Linux without `/proc/<pid>` | **no gate**: `#gated` returns want | **no gate** | key absent, so peers count its grant | no-op, no mark | none; refusal only `share` or `queue` |

The ceiling still sizes backlog shares in the no-tree state. `backlogShareSlots(ceil(ceiling), slots, least)` is computed from `cpus` alone. With 8 CPUs and 7 slots, one macOS daemon's backlog tier gets 6 and a checkpoint gets 7. Rust must not use `squeal-ps/src/darwin.rs` host `cpu_time` or the load average (`drive.rs` closure) in the pool. Changing that needs a human decision. The exec CLI already matches TS on macOS: with no `/proc` sample it keeps `max(1, floor(slots/2))` cores.

## C. Worktrees in one process

- **Id.** Use the registration's stored `worktree_id`: `squeal_store::layout::worktree_id_of_real_path`, sha256(realpath)[:16], identical to TS `worktreeIdOfRealPath`. Never hash a spelled root. Mark file name: `sha256(worktree_id)[:16]`. The holder row's `worktree_id` = the same id and `pid` = the clone's pid, so the exec CLI's blocker accounting (`hold/permit/marks.rs:141-170`) and `squeal ps` attribute permits to the right root.
- **Incarnations.** NOTES allows a retiring and a replacing incarnation of one root at once. Keep one mark per worktree id: it states the sum of its live incarnations and is cleared only when the last retires. D10 keeps a TS daemon of the same worktree from running alongside.
- **CPU.** The tree can be measured once per clone (one process tree holds every root's runners). Split the measured cores across roots' marks in proportion to workers held (leased plus unleased). Before the first sample, count 1 per worker. The sum must equal the clone's measurement, never N times it. The gate's "own" term is the clone total.
- **Shares.** Read the directory excluding **every** own root's mark: otherwise the clone counts its own cores twice and sees stale sibling demand. Then add each sibling's in-memory demand `{id, want, since, slow, least, project}`, so a share read never drops a sibling that waits. Serve own roots in TS seniority order within one look (`bySeniority`), recomputing after each take. The floor treats siblings as others: a waiting root gets `fewest` only while no own or foreign mark holds a background permit.
- **Project cap.** Use each root's own `capacity.projects` entry, keyed by its repository root (main worktree root, or the git dir for bare and separate-git-dir layouts; C10). Two roots of one repository share the cap. Roots of different repositories in one clone do not.

## D. Smallest safe architecture

1. **Host agent** (daemon thread, one per clone). It alone takes, holds and closes permit connections, reads and writes marks, and samples CPU. It sleeps on one condvar until the earliest of: new demand, a release, the 2 s recheck, or the 10 s refresh. That is one deadline for the clone, no timer per root, and no extra wake for an owner.
2. **Owner side** (in-memory, inside `Turn::offer` under the existing mutex). For leased kinds, available = min(existing clone free, permits staged for this root). On a denial, record `{want, least, kind, lane}`, signal the agent, and return `retry_at = max(now+25, agent.next_look)`. The 25 ms poll then stops spinning during a long host wait. Staged permits expire with the existing 250 ms waiter interest; on expiry the agent closes them. This mirrors TS runner-host admit/claim (`remote/admission.ts`: a grant held for its run, 30 s), at the clone's shorter interest.
3. **Release.** `settle` records the actual allocation in memory. The agent closes permits on its next wake, which the release signals at once. Charge until ack is kept. Width beyond the actual allocation goes back (TS `shrinkTo`).
4. **Kind mapping.** Turn and Backlog map to `backlog`, lane `fast`. Batch, or a tier holding an explicitly requested file (`Entry.requested`, TS `poolKind`), maps to `checkpoint`. Slow maps to `checkpoint` with lane `slow` for a low-priority group, else `fast` (`slow-tier.ts:708`). Edit and other Unleased allocations hold no permits but count CPU through `running`. Remote takes nothing (D18 amendment). Lint first pass and idle re-lint: `take(1,"slow",1,"backlog")`; edit lint runs as `running(1)` (`lint/pass/parts.ts:268-269`).
5. **Handoff boundary with 358.** `Permit::away` returns the root's host permits. `Permit::back(want)` mirrors TS `TierPermits.back`:
   - Not away (no `gaveBack`): keep the held lease and return its grant, with no release and reacquire.
   - Unleased before: stays unleased with no host term. That is the edit exemption, distinct from fallback.
   - Away: stage under the tier's original kind (backlog under the ceiling; promoted batch fallback as checkpoint, outside it, D18 2026-12-12). Ask for want = the grant given back, least = min(that, the tier's least).
   - Return `Some(0)` until the agent has staged a grant.

   Fallback permits appear in that root's worktree mark as `grant` (and `background` when backlog). Remote-only work appears in no local mark; it is the destination's runner-host mark. 357 owns the `back` and `away` host API; 358 owns its callers (`engine/assembly/host/routed.rs`).

## E. Ordered slices with disjoint files

1. **Pure policy.** Port `fairShares`, `gatedPermits`/`gatedCores`, `backlogShareSlots`, `servedBefore`, `refusalOf`, the floor and since/served bookkeeping as one `look(view, ask) -> outcome` over injected marks, readings and wall clock. Files: `squeal-scheduler/src/capacity/host/` and `squeal-scheduler/tests/capacity_host/`. Move `status_at/estimate/pool.rs::shares` to call it later.
2. **File layer.** Permit take/probe/hold, mark write/read/clear, private dir. Files: `squeal-presence/src/host/pool/` and its tests. The CLI exec may migrate later, not in this row.
3. **Agent.** Thread, config, CPU tree (`squeal-ps` `measure`), per-root marks. Files: `squeal-daemon/src/host_pool/`, `squeal-daemon/tests/host_pool/`.
4. **Owner seam.** Host term in `Capacity`; `register(worktree_id, project)`; Ask pool kind; `back`/`away`. Files: `squeal-scheduler/src/capacity/{mod,handoff,analysis}.rs`, `lib.rs` (Ask field), `width.rs`/`groups.rs` (set it). This runs after 353, which owns `capacity/` now. Coordinate `handoff.rs` with 358.
5. **Wiring.** `service/mod.rs` (construct, stats) and `registration/drive.rs` (pass id and project).
6. **Later parity, each separable.** Tail shrink per ended file (Rust charges until ack); quiet `expectBacklog`; lint host permit; pool-wait publication and the D18 log lines.

## F. Executable controls (none run here)

- **CPU states** (pure, slice 1):
  - No tree: backlog want 10, cpus 8, slots 7, a foreign mark with 50 cores gives 6. No `cores` in the written mark. Edit writes nothing. Refusal is never `ceiling`.
  - Tree, no host: foreign 5.5 cores, ceiling 6 gives 1. Refusal is `ceiling`, with no log line.
  - Tree and host: host beyond the tree at 7 refuses, logs once per episode, and the floor serves the oldest waiter its `fewest`.
  - Plus a `cfg(target_os = "macos")` test that the pool's tree source is `None` even though `squeal-ps` has a darwin source.
- **Same process** (slice 3): two roots on different worktrees with 4 measured cores. Their marks' cores sum to 4, and each id matches `worktree_id_for(root)`. With root B waiting, a look for root A includes B's demand. Two incarnations of one root write one mark, cleared after the last retires. Two roots of one repository share the project cap.
- **fd hazard** (slice 2): hold a permit, run `read_record`, `permit_free` and the `ps`/estimate mark readers in-process, then probe from a child process: the permit must still be held. Negative control on Linux: `std::fs::File::open` then drop on the same path releases it, which documents the rule.
- **Cross-version** (slices 2 and 3): byte fixtures each way. A TS 0.1.812 `parseMark` accepts a Rust mark, and Rust parses TS marks, exec marks and runner-host marks. A live pair, gated on `node` and the TS tree: a TS `createPermitPool` and the Rust agent share one temp dir. Check: each sees the other's permits and demand, fair shares split 5+4 of 9, no index is double held, a SIGKILL of either frees its permits at once and its marks after 30 s, and a TS exec waiter is served before a younger Rust backlog tier.
- **Owner invariants** (slice 4): no I/O under `Turn::offer` (a host fake panics if called on the owner thread); `usage().local + reserved <= limit`; Edit and Batch FIFO precedence kept; denial keeps its place (353); staged permits expire at 250 ms.
- **Saturation and fallback** (with 358): local saturation with an idle destination and the reverse. `back` when not away returns the held grant. Unleased stays unleased. Promoted batch fallback is outside the ceiling. `not-run` never takes permits.

## Open questions

1. The ceiling on macOS: keep TS's no-gate behaviour (recommended, D15), or read the darwin host CPU. This is a human decision.
2. Tail shrink (slice 6). Rust holds permits until ack, so across processes a TS peer waits longer than with TS. Its cost was not measured here.
3. The group and slow slot files (`slow.lock`, `group.<name>.<i>.lock`, `dormant-listing.lock`; 004 D2, 019 D3) are separate from C10's pool. Rust daemons take none of them: a cross-version gap outside this row.

Sources: TS `src/core/capacity/{pool,marks,cores,share,background,quiet-demand,exec-permit,pool-holders}.ts`, `src/core/slow/{slot,slot-files,slot-holding}.ts`, `src/core/scheduler/{capacity,local-permits,slow-tier}.ts`, `src/core/runner-host/remote/admission.ts`, `src/core/ps/proc.ts`, `src/core/fs/git-layout.ts`; TS tests `test/capacity/*.test.ts` and `test/runner-host/remote/admission*.test.ts` as oracles. Rust: paths above, plus `squeal-scheduler/src/capacity/{mod,handoff,analysis,NOTES}`, `squeal-daemon/src/registration/drive.rs:184-231,468-480`, `squeal-remote/src/admission.rs`, `squeal-presence/src/host/{slot,permits}.rs`, `squeal-cli/src/{hold/permit,status_at/estimate/pool}.rs`. Specs 011 C10, 021 D18, 032 D15/D16, `research/beta-5-r6-load.md`.

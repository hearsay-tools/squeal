# R6 stopped launch: stop authority before launch (032-368)

Researcher, 2026-12-21. Source only: no build, test, probe or live state.
Compared: `squeal--v0.1.812`, 011 C9, 032 D15/D16, `tasks/wave-7.md`
(lines 162, 1938, 1976), R6 tree `0a4013b37b` (contains `33725b546b`; the
shipping hook files match it), and the 356 handoff `fa9e502aae`, which is not
an ancestor. 366 owns the shipping reproduction. Nothing here was run, so the
strongest tag in this file is `read in source code`.

## Answers

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Where does a stopped root spawn? | `squeal-cli/src/hook/provider.rs:62-64`: `connect_at` calls `launch::ensure_live` before any stop read. Preflight (`:98`) is a socket call to the Ready owner. | source |
| 2 | Which entries reach it? | Every `Session::connect` path. Shell: Start, SubagentStart, Prompt, PreInvocation, PostToolUse/Batch, Stop, SubagentStop, Interrupt and Before. Wait and StopSlow reach it only once `plan::observed` finds a stamp (`:240-241`). JS hosts: Pi and OpenCode `bind` (`:42-48`, `hook/bind.rs:35-39`). SessionEnd only pings and never spawns (`:276`). The 356 `Session::start` still calls `ensure_live_or_starting` first. | source |
| 3 | What does 0.1.812 require? | No spawn while a stop holds, and lifecycle work goes on. `ensure.ts` `ensure()` returns `"stopped"` before `ensureDaemon`. `registerFirst` reads the stop, still registers and returns `ensure: "stopped"`. `deliver()` still says owed text and the delta. 011 C9 (2026-10-26 amendment): "the stopped mark ... still blocks every spawn". | source / spec |
| 4 | Read-only gate vs `Git::preflight(..).finish(false, write)` | Different things. See D1. | source |
| 5 | Who serves history and registration without a daemon? | Cold Open: yes. Cold Preflight and Admit: no route in shipping. See D2. **Stop and ask.** | source |
| 6 | Active sibling, Starting join | Already correct: the hook joins and the daemon's strict preflight says Stopped. No new owner is needed. See D3. | source |
| 7 | Legacy marks, failed Git, changed prints, held and ordinary stops | See D1. | source |
| 8 | Status remedy | `squeal-status/src/notice.rs:170-178` matches TS `src/cli/status-stale.ts:121`, so the defect is SHARED. The fix is a different suggested command, which is a D15 policy question. See D4. | source / spec |
| 9 | Other defects found | The installed Pi and OpenCode `entry.mjs` calls `hook bind` with no stop check, and `bind` registers with no preflight. Validation itself was not run. See D5. | source path confirmed |

## D1. A read-only negative gate is not `Git::preflight`

`hook_presence::Git::preflight` (`hook_registration/environment.rs:117-130`)
is documented "Run 130 before ensure" and has no non-test caller. It runs
`StopCheck::validated(..).finish(false, write)`. `apply`
(`hook_presence/mod.rs:178-283`) **changes stop evidence**. On an ordinary
mark with a different print it takes the file flock and either removes the
file (a lift) or writes the adopted print (when `tree` is null). When a legacy
`daemon-stopped:` row exists, it first calls `write(LegacyChange)`, which is an
SQL commit to Main. With `strict == false`, a lost compare returns the latest
reading silently (`moved`). In the daemon, the strict path wraps only the
legacy write in owner admission (`service/preflight.rs:129-136`,
`change_legacy`). The file change runs outside it, with the mark's flock and
inode compare as its only authority. That is the same authority the CLI
(`lifecycle/marks.rs:35-37`) and the 0.1.812 hooks (`stopped.ts` `fileOutcome`)
use without a daemon.

A **read-only negative gate** may conclude only "this stop holds, do not
launch". It never lifts, adopts or migrates. It runs only on proven absence:
`socket::ping` returns NotFound or ConnectionRefused. A Ready or Starting
owner keeps today's join path.

| Reading (`Reading::validated`, no lock) | Gate | Who changes evidence |
|---|---|---|
| `untilStart` (file or legacy) | hold, no Git | nobody |
| ordinary, print equals `tree` | hold | nobody |
| ordinary, print `None` (Git failed or late; `tree_print` caps at 1 s) | hold, as `stopHolds` does | nobody |
| ordinary, print differs | launch | the daemon's strict preflight lifts it |
| ordinary, `tree` null (the stop could not print) | **decision** | adoption is a write |
| legacy shadow needs a change | launch | the daemon (owner admission) |
| Fresh, Open, no mark | launch | none |
| unsafe mark, read error | fail closed: MISS, no launch | none |

Before it returns "hold", the gate re-reads with no Git and requires
`prior.same(&now)`. If `squeal start` clears the mark in between, the gate
launches. A gate never writes, so a timeout or race cannot lose a stop.

**Double print.** In the lift case the gate prints, and then the daemon's
strict preflight prints again: up to 2 x 1 s inside the hook's 2 s budget
(`Session::connect`, `:59`). The likely result is a MISS on the lifting
boundary and a lift on the next one. Nothing is lost, but one boundary is
late. There are two ways to avoid it:

- Run the gate's Git only for ordinary marks. This is the default above.
- Allow a **file-only cold lift** through `finish(false, w)` with a `w` that
  refuses every legacy change. A legacy shadow then aborts before any file
  change, and the hook launches. This change has the same flock and inode
  authority as the daemon's file path. A `squeal stop` that races it replaces
  the inode, so the stop wins. If `ensure_live` then times out, the stop was
  still lifted by a real edit, as in TS. This option mutates evidence before
  launch, so it is offered as a choice, not as the default.

A **cold legacy change** needs proven absence under exclusive lifetime. That
means ping absent, `ServerGuard::acquire`, a re-read and `same` under the
guard, the commit through `History::private`, and writers closed before
release (the `preflight::child` shape, `service/preflight.rs:189-241`;
wave-7.md:1976, "admit a fresh inactive-root owner after Git"). Git runs
before the guard. These APIs are `pub(crate)`. Recommendation: no cold legacy
writes. Legacy mutation cases launch, and only the daemon changes them.

## D2. Owed history without a daemon: stop and ask

wave-7.md:162 planned "registration before ensure and end without launch ...
on proven absence only, a short-lived in-process clone writer with the same
lifetime guard, private socketpair". In shipping:

- **Cold Open is reachable.** `lifecycle::open_seeded(.., None, ..)` with
  `OpenTarget::Inactive { history: None }` goes through
  `lifecycle/client.rs:136-188`: ping absent, `ServerGuard::acquire`,
  `local_lifecycle`, `Writers::open`, `open_offline_checked`, then close.
  Only the `squeal_dev` provider uses it (`bin/squeal_dev/hook/provider/native.rs:57`).
- **Cold Preflight and Admit are not reachable.** `Target::Absent` calls
  `Pair::exchange(&self.dev, ..)` (`invocation/native/mod.rs:240-250`), which
  launches the `squeal_dev` child (`socket/pair/child.rs`, `preflight::child`).
  The shipping provider uses only `prelude_ready`/`admit_ready` ("so the
  shipping CLI never links the development child launcher", `:136`).
  wave-11a-2.md:27 keeps `private-pair` out of `squeal-cli`.

Today the spawned rootless clone serves the stopped root's history book. It
delivers the stopped header, owed registration text, owed failures, recorded
Stop facts, Leave marks and Before. If the spawn is removed and nothing else
changes, those deliveries are lost. 0.1.812 delivers all of them while
stopped. That loss is a D15 lifecycle and side-effect difference. **The pure
no-spawn change is not safe on its own.**

Decision needed. Options:

- **A.** Run history-only admission in-process in the CLI under
  `ServerGuard`. Reuse `service::private` (`prepare`, `dispatch`) without a
  pair or child, with Git outside lifetime as `preflight::child` does. This
  gives full parity and is the largest change. It reopens the wave-11a-2
  exclusion.
- **B.** Keep a spawn for stopped cold clones but make it history-only: no
  registration, and exit on its last history slot instead of after `EMPTY`
  (60 s, `service/registry.rs:26`). This is the smallest code change. It
  needs a C9 amendment, because C9 says the mark blocks every spawn.
- **C.** Gate and cold Open only. Hooks are silent while a cold clone is
  stopped. This is a D15 loss and needs a waiver. Not recommended.

Recommendation: **A** if parity governs, **B** if the human amends C9.
Without that decision, no repair should ship.

## D3. Sibling, Starting join, 356

- **Active sibling (Ready).** `ensure_live` joins. `service/preflight.rs:97-136`
  runs the strict `StopCheck` in the daemon, and `Launch::eligible` returns
  false while stopped. The history book serves news. There is no spawn. This
  is correct today.
- **Starting.** `ensure_live` waits for Ready inside the budget and spawns
  nothing. The 356 intent runs Preflight inside the daemon, and an ineligible
  stopped worktree is `Skipped`/`Ineligible`. If a stop arrives after the
  permission, the fence retires the registration (`intake.rs` `stopped_now`).
  The intent opens no consumer by design (D16).
- **Gate placement.** The gate must run before both `ensure_live` and the 356
  `ensure_live_or_starting`, and only when no owner answers.
- **Stop window.** A stop that lands after "launch" may still leave a spawned
  daemon. Its strict preflight then refuses registration. This is the C9 stop
  window (011-254 "Limits"). Later hooks join that daemon and do not spawn.

## D4. Status remedy (separate owner)

`no_daemon_notice` reads no stop. `status_lead` already has
`result.daemon.stopped`, `untilStart` and `startingSince`
(`squeal-presence/src/view.rs:122-140`). `code.rs:96` and `lint/mod.rs:91`
call it without a result. The correct remedies already exist as wording in
`squeal-text/src/detail/block.rs:285-294` and
`squeal-hooks/src/header/daemon.rs:89-95`:

- `untilStart`: only `<cmd> start`.
- Ordinary stop: "a hook starts one at the next edit, or `<cmd> start`". The
  next hook alone may not lift it: changes from before the stop are already
  in the mark's print.
- A start in progress wins over a stop (C9, 0.1.357 B1).

Owner: `squeal-status/src/notice.rs`. For `code` and `lint`, add a mark read
there, reusing the `squeal-presence` mark reader. **Policy conflict:** 0.1.812
prints the same wrong text. D15 says "a different suggested command cannot"
differ. A Rust-only fix therefore needs an approved D15 difference, as 362
had. TypeScript `src/` is frozen.

## D5. Pi and OpenCode bind: the source path is confirmed, not run

The callers and their preconditions, all `read in source code`:

- **Installed callers.** `squeal update` writes `entry.mjs` for both hosts
  (`squeal-cli/src/update/harness.rs` `entry()`, added in `0bb7658fd6`).
  - Pi: `squealExtension(async ({ cwd, by, signal }) => run(bin, ["hook",
    "bind", "pi", cwd]))`. The entry ignores `phase`. The shim resolves on
    `session_start` (`open`), on every `prepare` and on `end`
    (`rust/shims/pi/delivery.mjs:37-38,123`). The shim contract in
    `rust/shims/pi/NOTES.md` says "No launch on open or end". The shipped
    resolver launches on every phase.
  - OpenCode: `server(input)` calls `hook bind opencode <dir>` once, when the
    plugin loads.
  - Neither entry checks the stop mark.
- **Precondition inside `bind`** (`hook/bind.rs:20-36`). The only check is
  opt-in: a regular `squeal.config.json` or `store.sqlite` exists. Then come
  `Scratch::ensure_live` and `provider::bind`, which calls `ensure_live` (spawn
  or join) and then `register` whenever Stats shows no engine for the root.
  There is no preflight.
- **Daemon side.** `Service::register` (`service/registry.rs:229-312`) starts
  `owners.start(settings)` and reads no stop. `squeal-engine` has no
  stop-mark reader. After registration, an engine-targeted Preflight returns
  the engine without a Git stop check (`service/preflight.rs:111-117`,
  `Launch::eligible` `Source::Engine => Ok(false)`).

Conclusion: in a worktree under `stop` or `stop --until-start`, starting Pi or
OpenCode registers an engine for that root. The source path is confirmed.
Whether the engine then runs tests was not run. A focused 366 check would
decide it: run the shipped `entry.mjs` resolver in a held-stop worktree, then
read Stats roots and the runs table. 0.1.812 `pi/session.ts` goes through
`registerFirst`, then `stopHeld`, and neither spawns nor registers. Owner:
`provider.rs` `bind`. Run the gate (D1) and then the daemon Preflight before
Register. While stopped, return lifecycle pins without `registration`. Open:
whether the shims can serve history-only admission without a registration.
The NOTES name lifecycle-only pins for `open`/`end`, but not for `prepare`.

## Conclusion: smallest safe choices

Two fixes apply under every option:

- The `bind` fix (D5).
- The read-only gate (D1), run only on proven absence. It never writes, so it
  cannot lose a stop.

The status remedy (D4) is a separate decision.

The choice is who serves a stopped root's history when no daemon is live.
Costs below are read from source. None was measured.

| | A. In-process history owner, no dev pair | B. Documented history-only process exception | C. Silent while stopped and cold |
|---|---|---|---|
| What the user sees | No Squeal process while stopped, as in 0.1.812. Header, owed news and recorded Stop are delivered. | A short-lived `squeal` process appears while stopped. It never validates. News is delivered. | No process and no stopped header. Owed failures wait until `start` or a live sibling. |
| Per-hook cost while stopped and cold | Writers open under `ServerGuard` per hook. One Git print (up to 1 s) on ordinary marks, as TS pays. A sibling's launch waits up to the 2 s hook budget. | First hook after idle pays a spawn and Ready inside the 2 s budget. Then join cost only. Idle RSS of a rootless clone (not measured). | Gate cost only. |
| Code | Large. An in-process `service::private` step in `squeal-cli`, lifetime suspended across Git and output, the held-vote and `Offer` path. Reopens the wave-11a-2:27 binary scope. | Small. "No engine while stopped" for Register, intent and bind, plus exit when the last history slot idles, not `EMPTY` (60 s). Status must not read that process as a live daemon. | Smallest: the gate in `provider.rs`. |
| Policy | None. This is 0.1.812 parity. | Amend C9 "blocks every spawn" and record a D15 side-effect difference: a process TS did not start. | D15 waiver for lost news. Not recommended. |
| Race and timeout | Strict `StopCheck` under the guard, then Git outside it (`preflight::child` shape). Legacy changes run only under the guard. | Unchanged daemon authority. The stop window is as C9 already accepts. | Gate only. |

Recommendation:

- **B is the smallest safe choice** if the human approves an explicit,
  documented exception: "a history-only clone process may serve a stopped
  worktree's lifecycle; it never registers or validates and exits when its
  last history slot idles".
- Without that approval, **A** is the only choice that keeps parity. It is a
  larger row with its own review.
- In both cases, ship the `bind` fix first. It is a real stop bypass, not
  only a cost.

## Discriminating controls (for the repair row)

With the shipping CLI, each control asserts the lifetime lock holder, the
socket, the Stats roots and the persisted consumer and news rows. Each has a
no-mark negative control that spawns.

1. Cold clone, `untilStart`, every shell entry and `bind`: no daemon, no
   registration. Run with the D2 option chosen: owed news either delivered
   (A or B) or absent (C, waived).
2. Ordinary stop with an unchanged print: no spawn. Edit after the stop:
   spawn, lift, register (366 restart rules). Git missing or slow: hold.
   `tree` null: per decision.
3. Legacy row only (held, equal, changed): the changed case launches and the
   daemon lifts it under admission. File and shadow together.
4. Ready sibling and Starting sibling (356 intent): no second daemon, no
   registration, sibling unaffected.
5. Races: `start` between the gate's two reads (launches); `stop` between
   "launch" and `ensure` (no registration; the daemon exits after its history
   is idle); `stop` during a cold file lift (inode change, stop wins); a slow
   print plus spawn at the 2 s budget (mark intact or atomically removed,
   never half).
6. Status, `code` and `lint` remedy across held, ordinary, starting and
   unstopped states, after the D4 decision.

## Open questions

- The D2 option (A, B or C). It needs a human or coordinator decision.
- Adopting a print for a `tree`-null mark: hold without adopting, which
  widens the 0.1.812 window in which an edit is missed, or adopt cold for
  file-only marks.
- A D15 approval for the status remedy, or leaving it SHARED.
- JS-host behavior on null pins (Pi, OpenCode). `squeal run` also starts with
  `ensure_live` (`run/live.rs:32-33`); its stop behavior is outside the hook
  scope and was not checked.

## Sources

- `squeal--v0.1.812`: `src/harness/shared/ensure.ts`, `owed.ts`, `deliver.ts`,
  `session.ts`, `pi/session.ts`, `src/core/delivery/stopped.ts`,
  `src/cli/status-stale.ts`.
- R6 `0a4013b37b`, `rust/crates/`: `squeal-cli/src/hook/{provider,bind}.rs`,
  `lifecycle/{stop,marks}.rs`, `status_at/preflight.rs`;
  `squeal-daemon/src/{hook_presence/{mod,legacy,file}.rs,
  hook_registration/environment.rs, service/{preflight,private,registry}.rs,
  service/registry/supervise.rs, lifecycle/client.rs, invocation/{plan.rs,
  native/mod.rs}, launch/mod.rs}`; `squeal-status/src/notice.rs`;
  `squeal-presence/src/view.rs`.
- 356 `fa9e502aae`: `squeal-cli/src/hook/provider.rs`,
  `squeal-daemon/src/service/{intake,preflight}.rs`, `socket/desk.rs`.
- Specs: 011 C9 (2026-10-26 amendments, 011-254, 0.1.357 B1); 032 D15, D16;
  `tasks/wave-7.md:162,1938,1976`; `tasks/wave-11a-2.md:27`;
  `tasks/beta-5-r6.md` (366, 368).

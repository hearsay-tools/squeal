# 032-169: First main Stop can pay a report it cannot make

**Admit the original registration with both side lines before committing its view.**
Do not wait for host acceptance to pay an ordinary first Stop.

All tags refer to [6f359b4ca9, TypeScript 0.1.811](https://github.com/hearsay-tools/squeal/tree/6f359b4ca928aaaa37342c9aa63e7a16632fb159).
D/H = `rust/crates/squeal-{daemon,hooks}/src`, F = D `service/hooks/drive`.
Numbers are UTF-16 units before JSON quoting.

## Reproduction [verified by experiment]

Temporary tests against unchanged product sources. Missing main, Codex,
`command="sq"`, three **non-active** Fast Stops, not a quiet continuation.
Project `app`, nodeTest, `suite` at `stop` selects only `x.test.mjs`;
`w` repeated N times at `manual` selects only `y.test.mjs`. Request only
`suite`. Engine evidence: x current, settled, test `red` fails; y actually
owned by the long group, no result or phase. Unlike [155](wave-7-registration.md),
confirming x cannot close y. Manual is deliberate: no independent required hold for y.
First probe with `suite` also manual failed `InvalidInput`: `request_groups`
requires Stop groups (`squeal-engine/src/assembly/groups.rs`).

| N | Rust Code registration | Rust first service reply | TS Claude context / Codex block reason |
|---:|---|---|---|
| 4 | progress hidden | Block 927, FAIL | 661 / 661, FAIL |
| 4,595 | progress hidden | Block 9,978, intact `Not shown` | 9,843, FAIL / 253, cut |
| 4,595 | counted | `Err(Unavailable)` | side variant not run |
| 5,000 | progress hidden | `Err(Unavailable)` | 10,000, clipped / 253, cut |

**Rust.** Extend D `../tests/service/fast/live.rs` `Case::new` with empty y
before register, `RED`, `fail()`, `call` through `Service::dispatch`.
For counted, insert only `pass:<worktree>` = `{"revision":1}` via
`sides.rs`'s Code writer before Stop. Even after refusal: active, zero holds,
one `consumer_views` FAIL matching `known_states` fingerprint, Groups set,
no `RegistrationOwed` or `dev.hook-seed`, one `dev.lifecycle-lines` and
one Code `dev-surface` stamp. Both subsequent Stops silent, idle, no receipt,
same payment. At 5,000, change `red` to pass, reconcile and request `suite`:
Prompt offered **`FAIL -> PASS`** (154), though no failure was offered.

Isolate the refusal on another missing session via `Service::event`:
`hook_registration::at_stop`, adopt, `Presentation::display`, `lifecycle::lines`,
compare `seed.render_complete` on that **same seed** with and without Code.
At 4,595, minimum intact budget 9,978 versus 10,031 with Code. At 5,000,
10,788 even without Code. Over budget: `Incomplete`, `delivery::at_stop`
returns `InvalidQuery`. Not a 1 MiB transport rejection.

**TS.** `test/harness/helpers.ts` `squealRepo` (Code off), remove default file key,
set x and y keys, apply `fail(check('red',x),'fail')`. `readLiveHeader`
shows one current and one not run in their respective groups. Separate
sessions, `runHook` and `runCodexHook` with `ensureDaemon` returning alive.
At 5,000 Claude keeps `why` but loses FAIL, omission disclosure and complete
group command. Both long Codex reasons equal `codex/output.ts::block` on
the Claude text: 8,000 cap cuts before the group, retains count and cut/status
pointer, loses `why`. First view already paid, no pending `HandOff`; abandon,
then two silent Stops, idle. Empty adapter stderr. Not identical provenance
or a process test.

From temporary trees, Rust 1.100.1, both `SQUEAL_NODE`/`SQUEAL_PEER_NODE`
orders (22.19.0 and 26.13.0), TS each Node:

```sh
# rust/: 1 passed per order (four disposable Scratch::initialize cases)
~/.cargo/bin/cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --lib debtless_169 -- --include-ignored --nocapture --test-threads=1
# TS fixture root: 3 passed per Node
pnpm --config.verify-deps-before-run=false exec vitest run debtless.test.ts --reporter=verbose
```

## Where the action disappears [read in source code]

- `src/harness/shared/stop.ts::newsText` registers in-turn **without**
  `owesText`. `src/core/delivery/{delivery,register,format}.ts` seeds before
  formatting, no held delta. Any known failure makes news. Without policy
  reasons, `src/harness/{claude-code/hooks/stop,codex/handlers,antigravity/handlers}.ts`
  give context, block, continue respectively.
- D `lifecycle/open.rs`: `consumers::open_at_stop` and `Header::save`
  (`hook_registration/mod.rs`) commit together. `context/seed.rs` captures
  attributed history in memory, not text debt. **Then** `lifecycle/sides.rs`
  seeds Code, Lint, saves lines in another Main job, binds. F `fast.rs`
  adopts before D `delivery/registration.rs` filters progress and renders.
  H `header/registration.rs`, `news/render.rs` reject clipped disclosure.
  `snapshot` error maps to Unavailable **before** `fast/{decide,output}.rs`
  can speak or count. F `effects.rs::checked` only encodes the reply. H
  `shell/output.rs` applies Codex 8,000 and Antigravity 10,000 separately
  from the shared 10,000. Thus even the 9,978 service Block is not proof
  of intact host delivery.

## Smallest split and test cuts [inferred]

1. Missing nonquiet main only, after 148 grace and absence win. Resolve
   presentation outside SQL. Under lifecycle exclusion after revoke/drain,
   split D `surfaces/{code,lint}` seed jobs into bounded read-only
   `SideSeedPlan { prior, record, line, effects }` and guarded application.
   Include Code `awaited` (currently written by `code/files.rs::registration`),
   lint reasons, exact marks and serial. Preview by identity, not
   `surfaces/patch.rs::Patch::read` (needs existing stamp) or `seed` (writes).
   Separate snapshots, no transaction or map lock across waits.
   Check 64 KiB encoded lines. Share one pure `delivery` helper for actual
   command, visibility and complete rendering. Reject invalid display early.
2. Pass frozen lines to Stop-only `Seed::save`. In Main recheck absence,
   seed and annotate as today, admit with `render_complete` **including sides**
   or roll back everything before side writes. No failures means no registration
   speech. Forbid bypass via generic `open(Open::AtStop)`. Return
   `Option<(Opened, Option<AdmittedText>)>` from `hook_registration::at_stop`;
   Fast adopts and carries only admitted text. Apply only frozen
   records to that generation under prior guards before binding. Never seed a
   later B for displayed A. Keep 163–165's proof separate: recorded scope
   without confirmation, never promote history. Recheck owner, policy, deadline
   and evidence. Race same-key B, withdrawal, side growth and replacement.
3. This closes deterministic registration overflow only. Inject rollback,
   timeout and crash at each store. After Main a partial prefix can survive;
   refuse incomplete binding, close admission on ambiguous ticket, drain and
   reconcile durable state on restart (`lifecycle/mod.rs::submit`), never
   replay or compensate. Test a generation-specific unfinished marker in
   scratch Main cleared with the final lines insert. Reject marked pins even
   on restore. Missing lines alone cannot distinguish paid ordinary headers
   (`delivery/registration.rs::clear`). Temporary ordinary debt is not
   equivalent: interruption before its clear leaves a repeatable prompt/tool
   header that can reseed B (`delivery::debt`, F `boundary/ordinary.rs`);
   Stop itself does not repeat it. Clearing before output still risks loss.
   Covering later failures requires private staging fenced from all readers
   through restart and guarded final Main publication **before output**,
   not a host vote.
4. Test no failures, exact fit ±1, astral text, long lint-off, policy prefix
   and stopped suffix. `stop_text::fast` adds reasons later: separately prove
   whole D9 reply and host fit or stage through that decision. Assert zero
   pin, view, marks, `awaited`, stamps and holds on failed preflight; a
   subsequent valid first Stop must still offer the failure. Kill after
   Main commit, reject output and lose reply: retain ordinary registration.
   Retain a no-delta hold only if its immediate count committed; a registered
   spoken delta still waits for acceptance. Assert unchanged A silent twice,
   changed fingerprint B once if accepted then quiet; no B payment by A.

**Open D15 decision for the human.** Refusal instead of continuation, altered payment,
missing commands, changed currency and different machine bytes are substantive.
Test a bounded alternative naming the group once in its exact run command,
with truthful counts, failure disclosure, `why`, status and side remedies.
If even those cannot fit, refuse before payment pending a contract decision.
Do not copy clipped prose, drop a warning or assume `status` replaces a remedy.

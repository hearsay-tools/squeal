# Before a tool call (032-90)

Private, pure decisions. Requires 86's `squeal-text` dependency. No shell,
SQL, filesystem lookup, engine call or host receipt. Inputs other than the
normalized `Event::Before` are *local* facts, never fields to add to a hook
request. Compare `src/harness/shared/{before-tool,deny,test-command*}.ts`
and `src/runners/*/describe.ts` at 0.1.811. No D15 wording exception.

## Assembly

1. Apply the adapter's guards first (including ignored forks). Use the pinned
   registered root, not a new root inferred from a tool cwd. Read that root's
   `interrupt.onRegression` and `testCommand.denyWhenCurrent` as `Policy`.
   For a candidate shell command resolve the event's exact `cwd` against the
   session's cwd, then realpath it. Supply `Resolved { input: cwd, context: &ctx }`
   with the original spelling, canonical `Context.root` and `Context.cwd`.
   None on failed resolution. Symlink aliases can reach the same root.
2. Call `let p = before::plan(harness, &event, policy, source);`. `Skip` needs
   no snapshot. `Resume` needs only the registered consumer. On `PeekPassToFail`
   ask 88 for **only** the untold `pass-to-fail` peek and its exact patch;
   pass the verified rendered delta (including the real CLI advice) as
   `Peek::PassToFail(&text)`. `Silent` means an actual empty peek. Use
   `Unavailable` for stale, incomplete or missing proof. Never substitute
   ordinary tool-boundary news, first observations or a recovery.
3. For `Plan::Test { request, .. }`, `request.command()` exposes the recognized
   `Command`. Only an available slot needs evidence. Gather the live context
   and a fresh, complete file inventory before the writer step. `Live` binds
   the same input, root and real directory. Recognition runs again with live
   projects and scripts. Pass `None` for absent proof. `Listing.configured`
   names **all** configured projects across runners. `omitted` is the recorded
   count, not inferred zero. A count other than `Some(0)` or any live
   `vitest.exclude` prevents Vitest resolution, not explicit other-runner files.
   `resolve(command, root, &listing)` returns ordered listing indices, not path
   IDs. Do not truncate before resolving or substitute the compact status.
4. Supply a `FileEvidence` per listing entry, keyed by project **and** path.
   Unselected files can have empty evidence. `engine_key` is present only for
   a verified current key at this closure. `engine` lists every observed
   check and outcome at it, **independently** of `states` (durable known
   states in their read order). Use the same `squeal_text` `TestFileRef`,
   `CheckId`, `Validity` and `SourceLocation` as status. Resolve inherited
   origins to their source root or leave it absent for the worktree-id
   fallback. File and test checks count separately. A failure is an answer.
   Missing, duplicate, stale, pending, unknown and mismatched answers are not.
   `fresh` needs a nonquiet refresh, final peer check and the original
   registration. `complete` requires agreement of the entire listing, policy
   and generation, including withdrawals without revision movement. D must
   fence those facts again at submission. Counts alone cannot supply them.
5. Under the consumer reservation, call `p.decide(consumer, peek, live)`.
   `Consumer::Unregistered` never writes. `Spent` means **any** stored value
   of `testCommandDenied`, including unreadable, otherwise `Available`.
   - `Allow(None)` writes nothing. `Allow(Resume)` resumes idle and clears a
     leaving mark without resetting Stop holds. `Allow(SilentPeek)` settles
     the silent peek immediately, heard/turn included. Pi skips ordinary
     calls and never resumes for a shell command.
   - `Spend { revision, selected, resume, reason }` requests the immediate
     conditional slot write, not a receipt. Resume if requested. In the
     ordered main writer check generation, slot absence and unchanged evidence
     in the transaction writing the revision. Only the winner returns the
     reason. Losing output still spends that slot. No replay on lost reply.
     87 owns clearing on a new start or end, not compact or another agent.
   - `HoldPeek { reason }` holds **all** the exact restricted peek effects,
     including heard/turn, for 95's timely positive verdict. Abandonment
     leaves the regression owed. Never consume a sibling's news or slot.
   - Use `Answer::Deny`/`Silent` for shells and `Answer::Reason(Some/None)`
     for shims. Check reply size before spending. No truncation of failures.

## Recognition and matcher inputs

Provide the root manifest's string scripts and `nodeTest` projects in policy
order (node, argv, cwd, env presence and include). For pytest and Jest use
absolute configured `dir` for arguments and `real_dir` for cwd equality.
Include every candidate, even ones defining env. Python `environment` is
the discovered environment directory or None. Jest `discoverable` requires
non-inline, config parent and project dir resolving to this cwd, exactly one
config candidate from Jest's standard names or a manifest `jest` key, readable
manifest if present, and that candidate resolving to the configured file.
Set `filtered` for nonempty include or exclude. Supply that dir's scripts.

`Listing.matching` is a pure `Matching` port, not a client assertion or a
callback that may wait. Supply exact JS facts outside locks:

- `lower(s)`: `s.toLocaleLowerCase()` for each fallback relative file path,
  each filter and `relative(root, resolve(root, filter))` (join to `/` when
  the filter ends in `/`). Use the session locale, never the daemon's.
- `jest(pattern, absolute)`: `new RegExp(pattern, "i").test(absolute)` per
  original argument and absolute path of **every** listed file of the project,
  including named files. Invalid pattern or missing fact is `None`, not false.

`Ordinary` provides Unicode default lowercasing and ASCII literal/dot Jest
patterns on UTF-16 units. Do not use it as an arbitrary JS regexp engine or
for locale-specific casing. Full parity needs the exact facts above; the
vectors exercise them, including `src/b+.ts` matching `src/b.ts` and a quoted
character class. Command grammar and filesystem identities require well-formed
text. Unrepresentable commands fall through, never lossy-convert. Reasons
retain UTF-16, including unpaired code units in diagnostics and test names.

## Proof and remaining work

From the repo root, `pnpm exec tsx test/contracts/hooks-before/generate.ts`
regenerates `vectors.jsonl` with disposable TS stores. The Vitest drift check
compares the entire file. From `rust/`, `~/.cargo/bin/cargo test --locked -j 2
-p squeal-hooks --test before` replays 94 grammar/selection cases, a multi-file
reason and 38 three-call sequences (lose, accept, accept) through the pure API.
The edit delta is a fixed input to the suffix, not a test of 88's renderer.
The live host, matcher-fact acquisition, snapshot joins, atomic race of two
commands, receipt and process interruption still need assembly proofs. A
shipping launcher comparison is Wave 10.

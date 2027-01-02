# 032-1232: when a hook cannot write its one-time notice

PASS bb8a9cb1fc9e4b139606dad675b75b382ae96bbe

No blockers, one proven note. The tested write failures left a notice for
the next eligible call. A late rollback can repeat a version warning after
a daemon change. The review bar treats that duplicate as a note, not a lost
notice, wrong result or hook overrun.

Base `6dbc3565c273b95e17494ec97b82b13f2e76d7d1`. The first commit,
`51cebb2a4c7819d5e6e9a31573658c284b0569f1`, changes only the two test files.
That is the red side below. The second commit supplies the repair.

## Verification

- Run 53282161190, probe `bc55d2a95d`, clean Linux checkouts, Node 26.13.0.
  `git rev-parse HEAD` matched each pinned commit. `pnpm install --frozen-lockfile`
  exited 0 on both. `git diff --check 6dbc3565c2..bb8a9cb1fc` was empty.
  Candidate `pnpm run lint`: `Checked 5712 files in 12s. No fixes applied.`
  28 warnings, 2 infos. `pnpm run typecheck`, `pnpm run build`: exit 0.
  `git status --short; git diff --exit-code`: clean.
- `cargo test --locked -p squeal-cli --test cli --` with the two names below,
  `--exact --test-threads=1`: before `0 passed; 2 failed`, exit 101. The next
  call lacked the hang line at `daemon/hung.rs:126`. The next start had empty
  stdout for `CI` at `daemon/sessions.rs:173`. After: `2 passed; 0 failed`,
  exit 0. Both tests use a read-only descriptor, not a broken pipe.

  ```text
  daemon::hung::a_stopped_daemon_is_told_once_per_session_and_so_is_its_return
  daemon::sessions::launcher_sessions_share_one_registration_but_validation_settings_must_match
  ```

- Candidate, same command with `daemon::budget:: lifecycle::other_version::
  daemon::saturation::full_registry_answers_once_and_never_blames_the_shared_process
  --test-threads=1`: `9 passed; 0 failed`.
- The workflow itself failed. After the capacity scene the probe could not
  acquire the daemon lifetime lock for the version stand-in (errno 11).
  The candidate checks above ran regardless. The before side completed.
  Run 53282942251, probe `fba2842a68`, repeated the candidate without the
  capacity scene. `cargo build --locked -p squeal-cli --bin squeal` and
  `python3 -u ../probe/.github/probe/unheard.py isolated` exited 0 on the
  clean pinned head. Same script, `INCOMPLETE []`.
- `squeal checks` and `squeal status --wait 60000` naming `waiter_lock/hung.rs`
  and `hook/provider.rs` in the review worktree: no verdict, daemon stopped,
  2,443 of 2,974 unknown. Not evidence for this candidate. Private material
  passed on the candidate (53281335505). No full CI result verified here.
  No local build, full suite or benchmark (beta review, process 6d).

## What the real hooks wrote

`python3 -u ../probe/.github/probe/unheard.py before` and `after` used the
compiled CLI and a fresh repository for each side. Output sizes below exclude
the hook whose reader closed. Normal hooks returned 0.

- Conflict on `NODE_ENV`. Close the read end before spawning SessionStart.
  The next two starts wrote 0 then 0 bytes before the fix, 340 then 0 after.
  For a long launcher path, limit the pipe to one page and read only the
  first 16 bytes (`{"hookSpecificOu`) while the writer is alive. Close the
  reader during output. The next two starts wrote 0 then 0 before, 1,490
  then 0 after. The readable answers named the variable, not its value.
- Start two readers together for the same session: two starts gave one
  notice. A start and the first prompt also gave one, from the start.
  The next start was silent in both cases on both commits. A prompt cannot
  deliver these notices (`squeal-daemon/src/invocation/mod.rs:282-291`).
- Hold the start on a full pipe after `.differs` exists. A prompt and
  another start were silent while the first owned it. Close the reader:
  the next two starts gave one then none on the candidate, neither before.
  A start is required to retry this particular notice. Killing the writer
  instead left the next start silent on both commits. No new crash guarantee.
- With `BEGIN IMMEDIATE` held on the store, a broken start, a readable
  start for another session and its prompt took 27, 27 and 16 ms after
  the fix (29, 29 and 15 before). The first session got its notice once
  after release on the candidate, not on the red side.
- Candidate only: hold 32 worktrees, close the reader on a start in the
  33rd. The next start wrote 240 bytes naming the limit, the tool wrote
  none. A fresh start and tool together gave one notice, the next tool
  none. These calls took 527 to 612 ms. `squeal-cli/src/hook/mod.rs:120-133`
  still allows 1.8 s for these events. The rollback adds no store write.
- Different version, using a local greeting stand-in as in
  `tests/lifecycle/other_version.rs`. With the same daemon incarnation,
  close the reader before the start. The next tool wrote 273 bytes then
  the next start none (both silent before the repair). Start plus prompt
  and start plus tool each printed once. A tool beside a blocked start
  was silent. After closing that start's reader, the next tools wrote
  273 then 0 bytes (both silent before).

## Proven note: a late rollback can delete a newer version warning

Run 53282942251, scene `other`, session `change`:

1. Hold SessionStart on a full pipe. Its `.other` mark names incarnation A.
2. Change only the incarnation in the next greeting. PostToolUse writes the
   B warning (273 bytes). The probe reads B in the mark while A is alive.
3. Close A's reader. The log says `AFTER FAILED A absent`. The next tool
   prints the identical 273 bytes (`REPEATED B True`), then silence.
   Before the repair, run 53282161190 kept B and printed nothing again.

In `rust/crates/squeal-daemon/src/waiter_lock/hung.rs:74-76,89-101`, the
writer holds a lock only while changing the mark. `untell` at lines 39-46
unlinks by name, not by the claim that failed. The new incarnation can
rewrite the same inode. In `squeal-cli/src/hook/provider.rs:533-540,756-759`
the code also infers a claim from text: `other` includes ordinary launch
errors (lines 209-216), not just successful `tell_other` calls.

Return the claim when the mark is actually written. Roll back only that
claim, checking ownership under exclusion against both a changed value and
a replaced file. Keep the write itself outside the lock. Retain the A/B
scene: the last two tools must both be silent. The normal failed write
still needs one retry, inside the existing hook budget.

## Limits

No proof of consumption after a successful OS write. A kill between mark
and output still costs one notice. No measurement of all possible timings,
non-Linux pipe behavior or a later ownership guard. The author tests cover
`.hung` with a read-only descriptor, not a partial pipe for that sentence.

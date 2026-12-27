# Wave 161: a test's scratch files keep the checkpoint's verdict (#382)

Approved by the human on 2026-12-22 ("Fix GitHub issue #382"). Evidence: `../research/issue-382.md`, fixture `../research/probes/issue-382/probe.sh`. Rust only (`rust/crates/`). Base: `8d26db0af5` (`cand/0.2.0-beta.7-r11`), later rebased onto the beta.7 tag. Coordinator 60735288 publishes: one tested commit per change, 032-526 first.

Both: test first; no edit to `src/`, `docs/board*`, versions, bundles, a key format, a store schema or the runner-host protocol. Leave `squeal-cli/src/warmup/mod.rs`'s no-verdict text and `squeal-engine/src/assembly/` to #381 (row 003-52, coordinator 64051640); ask before editing there. Isolate every daemon: temporary HOME and repository, stopped at the end. Done also means `cargo fmt --check`, `cargo clippy` and the touched crates' tests pass.

## 032-526 save the result of a test that writes scratch files (slice, `/worker`)

Outcome: a test that creates, reads and removes its own files inside the repository gets a saved result after at most one rerun, as stable 0.1.812 does.

Read: 011 C4; section 526 of `docs/specifications/032-rust-core/tasks/beta-7.md` on local branch `cez/60735288-records`; for reading only, TypeScript's `scratchOf` and `trackedRewrites`. Seam: `squeal-engine/src/outcomes/report.rs`, `covered`, which refuses any `rewritten` read. Owns: `squeal-engine/src/outcomes/`, `squeal-engine/src/listing/` and their tests.

Cases: an ignored scratch directory; a file a child process wrote there; a temporary file in a tracked directory the test lists; #382's unignored `src/.tmp-*/part.mjs`, seen by the watcher as two revisions. Refused as today: a tracked file rewritten by the run; an input another process changed during the run, also when it was changed back; a listing that moved during the run, also when reverted. If the third case and that last refusal conflict, report it and do not weaken the refusal. A file given up is named to the user, as in the stable.

## 011-500 a newer revision that moves no covered file (slice, `/worker`)

Outcome: a revision recorded after a checkpoint's no longer costs its verdict when it changed nothing the checkpoint covers.

Read: 005 D1; 011 C2, C4. Seam: `squeal-cli/src/run/selection.rs`, `wait`, whose revision check returns 3 before `update` compares keys. Owns: `squeal-cli/src/run/` and its tests. Read first the four commits ending at `2d4edabff7`, queued for a later beta; do not depend on them.

Rule: at the end, in one confirmed read, the verdict holds when the listed set of covered files, each file's input key and each result's currency are what the checkpoint selected. The line names the revision that was read, so it never claims an older one. Otherwise exit 3, naming the newer revision as today. Text, `--json` and exit code agree.

Cases kept: a scratch file created and removed; one that stays and no covered test reads. Cases refused: an edit to an input; a new, removed or renamed test file; a changed config or environment. An input edited and changed back during the run: the discarded run must have run again. Check that the daemon's own checkpoint record and `fullSuite` in `status --json` agree, and that `warmup` ends on the fixture; if either needs an edit outside `run/`, name it before making it.

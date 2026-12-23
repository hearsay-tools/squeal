PASS a8a73318ccc417cc7ff82c0506b65e03ab5ec7b2

Range: `149d40527df09c59a94d6fad6734f86f9183b366..a8a73318ccc417cc7ff82c0506b65e03ab5ec7b2`.
Zero blockers; no new proven findings. Reviewed row 032-525, third part,
under current `origin/main:docs/process.md` 6d and spec 032 D15.

## Verification

`export GIT_NO_REPLACE_OBJECTS=1` for Git; HEAD matched; tree clean.
From `rust/`, `RUSTUP_TOOLCHAIN=1.100.1`, isolated Cargo target,
`SQUEAL_NODE` = Node 26.13.0 and `SQUEAL_PEER_NODE` = 22.19.0:

```sh
~/.cargo/bin/cargo test --locked -j 5 -p squeal-daemon --features dev-harness --lib boundary::live::growth:: -- --ignored --test-threads=1
~/.cargo/bin/cargo test --locked -j 5 -p squeal-daemon --features dev-harness --lib journal::shared::tests:: -- --test-threads=1
~/.cargo/bin/cargo test --locked -j 5 -p squeal-daemon --test store_and_engine journal::peers:: -- --ignored --test-threads=1
~/.cargo/bin/cargo test --locked -j 5 -p squeal-engine --test keying globs:: -- --test-threads=1
~/.cargo/bin/cargo test --locked -j 5 -p squeal-engine --test peer -- --ignored --test-threads=1
```

**6, 5, 9, 5 and 9 passed; 0 failed.** No full suite.
The first invocation from the repository root selected Rust 1.99.1 and
refused before building. The commands above explicitly selected 1.100.1.

Red proof: in a disposable candidate archive, replaced the 22 changed
product Rust source files with beta.17 bytes, retaining the new tests and
scripted peer. The first command above gave **4 passed, 2 failed**, exit
101. Both unrelated-news tests returned `Unavailable` instead of delivering
the saved failure. Startup, moved-input, same-file and simultaneous-growth
controls passed. Candidate product bytes were then restored.

Five temporary archive probes passed with Node 22.19.0 / peer 26.13.0:
`cargo test --locked -j 5 -p squeal-engine --test peer reviewer:: -- --ignored --test-threads=1`
(3 passed), then the same command with filter
`reviewer::several_file_growths` (1 passed), and
`cargo test --locked -j 5 -p squeal-daemon --test store_and_engine reviewer_merged_growth -- --ignored --test-threads=1`.
They compared 14 scan-step injection points and new, renamed and reprojected
files with fresh seeded engines; rejected a pre-growth run's old selection;
combined two growths; and restored an unrelated NULL key in the same snapshot.
These are supplemental evidence, not exact-tree certification. One probe
initially failed to compile because it used unsupported JSON mutation;
corrected before running. All temporary tests were removed.

`squeal checks` listed zero test files and no Rust coverage. `squeal status`
reported revision 0, remote dormant and tests not listed. No affected verdict
is claimed and no remote was woken. Per brief, no pnpm checks, benchmark,
installed cutover or rollback run. CI and package gates remain with the
coordinator and are unverified here. Beta 6d replaces the stable benchmark gate.

## What fits

- `observed.files` is consumed by project and test path in `keying/plan.rs:197`.
  Paths, modules, directory expansion, trees, `Others` and edit routing do not
  turn one file's reads into another file's key inputs. Startup and module
  glob growth still take the whole project, including mixed-family deltas.
- An unlisted file's growth still joins the union for its successor. Cold,
  native, dormant and doubted inventories reconcile. Pending writes refuse
  a merge until acknowledgement; a late inventory checks the old applied
  stamp before advancing project stamps. Old runs cannot become current at
  a selection missing the new reads. The journal tests retain the same-file
  withdrawal, delayed-result and rollback guarantees while adding the
  unrelated-file preservation case.
- `restore_keys` also withholds NULL rows returned alongside a successful
  merge. Publication compares against durable key rows, so an unchanged
  in-memory key still replaces NULL. Multiple growths, duplicate learning,
  simultaneous owners and restart have focused controls. No lost restoration
  was found. `grown` clears at publication; removal or a published unkeyable
  row therefore does not leave `untold` holding hooks forever.
- The first-directory shortcut still rejects changed old views, revisions,
  touched files, patches, invalidations and watch loss. Environment, walk,
  glob and declared directories are excluded by `awaits_reads`. No new
  membership escape was established. Native pytest emits no directory reads;
  directory history inherited across different runners was not exercised.
- `Confirm { pin_idle: true }` serves publication comparison only. Its callers
  retain disk, producer, ledger, growth and full-evidence equality checks.
  The hook view withholds grown keys; `untold` refuses their unpaid failure
  or recovery until the replacement key decides it. It does not promote an
  ordinary status, explicit run or checkpoint to readiness.

## Mixed versions and stamp

Source audit, not a live binary-pair test: beta.17 and beta.18 share one
native clone owner; the other version is refused by `launch/mod.rs:118`.
Stable reads the unchanged maps and polls their digests, so native-to-stable
growth retains its normal refresh path. Rollback changes no schema, stored
encoding or key format, and both startup readers load the full observed union.

**Pre-existing compatibility limit, not a finding against this range:**
`journal/mod.rs:267` skips loading when the Rust growth stamp is unchanged;
stable's `src/core/keys/shared-paths.ts:162` writes maps without that stamp.
Stable-to-running-native growth can therefore wait for another Rust growth
or restart. Beta.17 has the same code. Do not describe that direction as a
verified live compatibility guarantee.

All 43 stamp files are version substitutions, built plugin version bytes or
matching fixture expectations. Stable Codex and Antigravity pins remain
0.1.812. No product patch is hidden in the stamp. Preserve the final disk and
shared-store comparisons, startup barrier and running phases in follow-up work.

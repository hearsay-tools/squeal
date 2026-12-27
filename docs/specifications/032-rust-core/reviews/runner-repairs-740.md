PASS bb28cb8e946ecbebf08b1192c931b72701055e7a

**0 blockers, 0 should-fix findings, 1 known non-blocking limit.** The exact candidate does not save a result at an unsafe key, lose a syntax alert, or emit a duplicate failure/recovery alert in the required probes.

Reviewed `8d5025e1b82314979e3c40ae9695dde93d6f3e00..bb28cb8e946ecbebf08b1192c931b72701055e7a`. A fresh sandbox was populated from the candidate archive. Its tree hash was `01333ace7a51eb455afa1c1c600d44872db734c9`, equal to the candidate commit tree, and `git status --short` was empty before and after the runs.

## Required run 1: changing hidden module

Only the `stood` closure in `rust/crates/squeal-engine/src/outcomes/mod.rs` was changed to always return `true`. With that single refusal guard disabled:

```text
cargo test --locked -p squeal-engine --test assembly proof::computed
running 13 tests
... 9 passed; 4 failed ...
test result: FAILED. 9 passed; 4 failed

cargo test --locked -p squeal-engine --test assembly proof::graph
running 8 tests
... 8 passed; 0 failed ...
test result: ok. 8 passed; 0 failed
```

The four computed failures were the hidden-file-change-after-read, revision-during-run, change-and-return, and peer-names-during-run cases. The graph tests passed because they do not exercise the refusal decision. This shows the tests detect the guard itself rather than merely detecting a missing computed-import result.

I restored the original closure, ran `cargo clean -p squeal-engine`, and reran both targets:

```text
proof::computed: test result: ok. 13 passed; 0 failed
proof::graph:    test result: ok. 8 passed; 0 failed
```

Two additional throwaway cases passed on this exact tree. In the first, two pytest files in one batch loaded the same hidden module; the hidden file changed after the first read and was restored before the second read. Both test results passed, but the engine returned `Stale`/`Unstable` with empty states and no current result. In the second, a pass was saved, the engine was restarted with no learned store state, and the hidden module was changed while it was down. The restart ran the test and recorded a failure, never the old pass.

The typed `Gap` handling was checked at every reader:

- `Inventory::incomplete` exposes only `Gap::Unverified`; `Inventory::gap` preserves both variants.
- `scan.incomplete` and dormant discovery use the same type and retain learned notes.
- completion compares the complete `Gap`, so a mark cannot silently disappear.
- result writing refuses every gap until the run has the matching learned key.
- `run.rs` reports learned results as accepted and unverified results as unknown.
- peer takeover skips every marked file, including learned files.
- dormant listings and owed work keep unverified debt unresolved across restart.

## Exact release package and required run 2

The package was built from this exact tree with:

```text
pnpm install --frozen-lockfile
cargo build --locked --release -p squeal-cli
```

`bundle.json` reported:

```text
version: 0.1.812
platform: linux-x64
target: x86_64-unknown-linux-musl
commit: bb28cb8e946ecbebf08b1192c931b72701055e7a
```

`git diff --exit-code -- rust/crates/*/src` returned 0, so the product source in the package build matched the candidate tree. I then ran the supplied `syn.mjs` and `dyn.mjs` probes against stable 0.1.812 and this package.

For syntax errors in a module, in a test file, and present at the first start, stable and the candidate each delivered exactly one failure alert and exactly one recovery alert after repair. The `wrong` control also produced one failure and one recovery. No duplicate alert appeared.

| dynamic case | stable first `--all` | candidate first `--all` | after the edit |
| --- | --- | --- | --- |
| computed import in test | exit 0, 6/6 current | exit 3, abandoned checkpoint, 5/6 immediately | all 6 settled; 1 failing test reported |
| computed import in module | exit 0, 6/6 current | exit 3, abandoned checkpoint, 5/6 immediately | all 6 settled; 3 failing tests reported |
| computed import in `conftest.py` | exit 0, 6/6 current | exit 3, abandoned checkpoint, 5/6 immediately | all 6 settled; 1 failing test reported |
| plain project with no computed import | exit 0, 6/6 current | first attempt timed out at exit 3 with 5/6 pending; rerun exit 0, 6/6 current | no spurious failure |

The candidate's three computed-import checkpoints have no verdict and never claim a pass. Each settled all six files without another request. This is the known row-032-735 checkpoint race, so it remains a non-blocking limit for row 740 rather than a wrong-result finding.

## Required run 3: folder listing

With a test importing every `*.py` file in a folder, I added an unlisted failing `plugins/b.py`:

- stable kept the old 2/2 pass;
- the exact candidate kept the old 2/2 pass and reported no failure for the unobserved file.

As the case where stable does run again, I changed the loaded `plugins/a.py`. Stable reran and reported one failure. The candidate also reran and reported one failure after its initial checkpoint settled. The candidate's first checkpoint in both folder cases showed the known row-735 exit-3 race, but no wrong pass or false failure.

## Other checks and test strength

On the exact tree, `cargo fmt --check` exited 0. The release-workflow command `cargo clippy --locked --features squeal-daemon/dev-harness --all-targets -- -D warnings` completed with `Finished dev profile` and exit 0. The exact proof targets were 13/13 and 8/8 after the clean.

The changed test helper removes the old raw-payload helper, but the replacement computed tests assert stored outcomes, key changes, restart behavior, observed hidden input, and failure/recovery paths. The guard-only mutation caused four computed tests to fail while graph tests stayed green, so the assertions were not weakened into a pass.

`squeal checks` reported the default tests check, but its remote remained dormant. `squeal status --wait` supplied no verdict for the Rust paths, so Squeal provided no independent validation for this review.

## Not tested

I did not run the full CI suite, macOS or Windows, pytest-xdist, or every remote-worker transport. The live Docker probe was not repeated; the Rust container fixture remains covered by the unit proof. The row-735 checkpoint race remains until its separate repair is landed.

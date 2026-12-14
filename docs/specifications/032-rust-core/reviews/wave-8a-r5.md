# Spec 032 Wave 8a R5: FAIL

**1 proven blocker (B3), 0 should-fix, 0 nits.** The two [R4](wave-8a-r4.md) import cases and S1 are fixed. B3's completion rule still fails: when the host rejects one of B's own items with a plugin-defined node ID, it can export only B's passing test as a completed file.

## Verification

2026-12-14, `cand/032w8a-r5`. Narrow review of R4 and `git diff f2f90cc944..0ad9c44112` (six files, 180 insertions, 116 deletions). Paths below are relative to `rust/crates/squeal-hosts/` unless stated otherwise.

```text
export GIT_NO_REPLACE_OBJECTS=1
git rev-parse HEAD
0ad9c44112579c3ca2bb06394d76344ecbb0496a
git merge-base HEAD 626eebd26455d9aca01a5ebe653577daa0e46361
626eebd26455d9aca01a5ebe653577daa0e46361
git diff --check 626eebd264..HEAD   (empty)
pnpm install --frozen-lockfile      Done in 179ms using pnpm v12.15.0
pnpm run check:board                board: 161 files, 333 open and Triage rows, ok
pnpm run check:private              private: 9214 added lines in 68 files over 626eebd26455d9aca01a5ebe653577daa0e46361, ok
                                    SQUEAL_PRIVATE_DENYLIST is empty; the private denylist rule is skipped
pnpm run lint                       Checked 5483 files in 1842ms. No fixes applied. 3 warnings, 2 infos.
pnpm run typecheck                  tsrs --fast --noEmit (exit 0)
pnpm run build                      tsrs --fast -p tsconfig.build.json && pnpm run build:plugin (exit 0)
git status --porcelain              (empty)
cd rust
cargo fmt --check                   (exit 0)
cargo clippy --locked -j 2 -p squeal-hosts --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 9.75s
cargo test --locked -j 2 -p squeal-hosts
tests/hosts.rs: 89 passed; 0 failed; 0 ignored (Linux). Unit and doc tests: 0 each.
cargo test --locked -j 2 -p squeal-hosts --test hosts -- pytest::provenance pytest::real container::execution --nocapture
live pytest 9.2.0 on fixture copy
27 passed; 0 failed; 0 ignored; 62 filtered out (no offline skips)
```

`squeal checks` lists no Cargo suite. From the root, `squeal status --wait 60000 $(git diff --name-only f2f90cc944..HEAD)` exited 3: `No verdict: no test file's closure holds` each of the six paths. Subsequent `squeal status`: 0 known failures, 1 of 2,892 unknown (`test/checkout/left-under.test.ts`, not selected). No local full suite, live Docker or step 6c benchmark. No benchmarked subsystem changed.

`gh run list --commit 0ad9c44112579c3ca2bb06394d76344ecbb0496a`, `gh run view <id> --json headSha,status,conclusion,jobs,attempt` and `gh api repos/{owner}/{repo}/actions/jobs/<job>/logs`. Exact SHA, attempt 1:

| Workflow | Run | Jobs / conclusions |
|---|---:|---|
| Rust | 49340615884 | Success. Ubuntu 24.04 x64 151834549915 and ARM 151834550016: 89 host tests passed each. macOS 26 151834549367: 87 passed. All three: 0 failed, 0 ignored. |
| Rust parity | 49340615936 | CLI parity 151834548946 in progress at 18:00 Europe/Warsaw (Clone daemon on both Node pairings). |
| Private material | 49340615937 | No private material added 151834549755 success, 9,214 added lines in 68 files. |

The macOS log shows `scoped_git_outside_private_authority_and_legacy_compare_inside_it ... ok` at R4's stopping point, then `Running tests/hosts.rs` under `squeal-hosts`. Both import tests, the rejected-item test and the nested rejection and payload exit tests reported `ok`. The valid nested launch test is Linux-only. Cargo's captured CI output does not establish offline pytest availability. The local `--nocapture` run does.

## Blocker

### B3, proven: a rejected item still leaves its file complete from a passing subset (032-276)

`src/pytest/run/events.rs:58-89` can identify a unique physical B but fail to find the node ID prefix among requested logical names or pinned paths. For an item containing `::`, it then returns `None` without marking **any** file incomplete. `report.rs:199-206,222-234,265-280` drops that item, joins B's other phases and retains the nonempty report. `finish.rs:98-127` sets runner failure but still exports the subset when A is unfinished or another failure accounts for exit 1. This violates R4's explicit completion rule, 007 D3/D6 and 032 D15. The evidence is a host report, not a live store write.

**Reproduction.** A temporary `rustc --edition 2024` driver linked the clean test build. Use `tree()` and `real::install` as in `tests/pytest/provenance.rs:226-249`, `Project::default()`, `read_environment`, `run_pytest` on A then B in one batch, with `pool.ended` copying the events. No forged JSONL or edits to pytest internals. The project plugin gives one item a suite prefix. Its parent and path remain B.

```python
# test_a.py
def test_a(): assert False

# test_b.py
def test_bad(): assert False
def test_b(): pass

# conftest.py
import pytest
class Case(pytest.Item):
    def runtest(self): getattr(self.parent.obj, self.name)()
def pytest_pycollect_makeitem(collector, name, obj):
    if name == 'test_bad':
        return Case.from_parent(collector, name=name, nodeid='suite/' + collector.nodeid + '::' + name)
```

Both `suite/test_b.py::test_bad` and `test_b.py::test_b` had B's absolute item path. The first call failed, the second passed. Rust returned:

```text
Completed Some("pytest: conflicting file identities or an unassigned failure in test_a.py, test_b.py") Some(1)
[("test_a.py", [("test_a", Fail)], false), ("test_b.py", [("test_b", Pass)], false)]
```

The last boolean is `file_error.is_some()`. Replaying that JSONL with `pnpm exec tsx` through `parsePytestEvents` and `readBatch` from the repository's `src/runners/pytest/run/{events,report}.ts` gave:

```text
[["test_a.py",true,[["test_a","fail"]]],["test_b.py",true,[["test_bad","fail"],["test_b","pass"]]]]
```

Removing only `'suite/' +` restored both B results in Rust with no runner failure. With the prefix present, prepend R4's `import os; os.unlink('test_a.py'); os.symlink('test_b.py', 'test_a.py')` to A. Rust again returned exit 1 and runner failure, this time with **only** `[("test_b.py", [("test_b", Pass)], false)]` completed.

**If authorized:** one owner should make rejection account for the file whose completeness it invalidates. For an unrecognized logical prefix and unique physical owner, withhold that file rather than certify its remaining passes unless ownership of every item can be proved. Do not apply this fallback to a known logical A retargeted to B. Add both variants above and the unprefixed control beside the import regressions. Keep A's independent result when not retargeted. Do not use the definition location to infer ownership.

## What fits and next inputs

- **B3 controls:** `events.rs:52-78` now compares the rootdir-relative node ID with the pinned physical path. `report.rs:93` still records the source location. In real pytest, `from test_a import test_shared` kept A's `test_shared Pass` and B's `test_shared Fail` (source A) and `test_b Pass`, exit 1, no runner failure. With the retarget, A was withheld, runner failure was set and B kept **both** results. The nested-root mismatch and null path controls withheld A despite its other pass. These controls cover recognized node IDs.
- **S1 resolved (032-277):** `src/container/preflight.rs:55-73` checks each target in a subshell, up to five scripts then a binary. `docker.rs:63-70,149-157` distinguishes the `missing` sentinel from a numeric payload exit. A temporary Linux driver using `tests/container/fixture.rs` and `vanished` observed `#!./interp` to `#!/no-such-interpreter`: `started=false Err(CommandMissing)`. Here `started` measures the payload marker, not a field of `Refusal`. A valid two-script chain wrote the marker and returned `HostOutcome::Fail` with 127. Direct scripts wrote it and returned `Fail` with 126 and 127. Five scripts started; six refused without a marker. No should-fix or nits.

Do not land. Repair 4 was authorized for R4. Return the residual B3 reproduction to the human under process step 6 before another repair. No frozen-surface change is needed for conservative withholding. A green workflow cannot replace a passing review.

# Second opinion: stored pytest and container results (032-736, 032-741)

**BLOCKED. Two proven blockers in 736, no separate blocker found in 741.**
Reviewed `304a36fbeca07b732609f0c1e4b2d0e84fc9a615..a08a743a1f26f63033c63f15bf4a47a8d062d34f` on 2026-12-26. In both cases the second worktree reported an inherited pass, even after a restart. Stable ran the file and failed it. Direct pytest and a forced run of the candidate both failed it too. Both blockers were sent to the coordinator.

## Verification

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD; git status --short` before each group on boat.dev: `a08a743a1f26f63033c63f15bf4a47a8d062d34f`, no paths. The range has 21 commits (`git rev-list --count`), including a test for 032-870. I used the endpoints.
- `cd rust; cargo build --locked --release -p squeal-cli; target/release/squeal --version`: exit 0, `0.2.0-beta.81`. `node --disable-warning=ExperimentalWarning plugins/claude-code/dist/cli/squeal.mjs --version` from `git archive squeal--v0.1.812 plugins/claude-code` (`ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`): `0.1.812`. Node 24.22.1, Linux x64. `cargo fmt --check`: exit 0.
- `pnpm install --frozen-lockfile && pnpm run lint && pnpm run typecheck && pnpm run build`: exit 0. Lint checked 5,594 files, 3 warnings, 2 infos. **Not a clean TypeScript rebuild**: five plugin `dist/cli/squeal.mjs` files and `plugins/codex-runtime/runtime.json` changed. No `src` or plugin diff in this range. I restored just those generated outputs in the sandbox, verified a clean checkout and repeated the release build before the probes.
- `squeal checks`: 0 test files here. `squeal status --wait 60000` on the range's changed `src` paths twice: no verdict, revision 0 still not listed after 60.1 s each. `gh run list --commit a08a743a1f26f63033c63f15bf4a47a8d062d34f --json workflowName,status,conclusion,databaseId`: `[]`. No exact-head CI or paired performance result verified. The comparisons below are correctness checks, not a benchmark.

Focused tests on the clean checkout, from `rust/`:

```sh
export SQUEAL_NODE=$(which node)
cargo test --release --locked -p squeal-engine --test assembly -- native::proof::stored native::proof::restored --test-threads=3
# 14 passed, 1 ignored
cargo test --release --locked -p squeal-engine --test assembly -- native::proof::restored --ignored
# 1 passed
cargo test --release --locked -p squeal-daemon --features dev-harness --test store_and_engine -- registration::other_runners --test-threads=3
# 12 passed, 7 ignored
cargo test --release --locked -p squeal-daemon --features dev-harness --test store_and_engine -- registration::other_runners::pruned::a_set_that_lost_its_failure registration::other_runners::refused::a_computed_import registration::other_runners::a_second_worktree_takes_over_node --ignored --test-threads=3
# 3 passed
```

## What must hold

Paths below are under `rust/crates/`. Engine paths start at `squeal-engine/src/assembly/`.

1. **One whole observation, at this key.** `squeal-daemon/src/results/dormant.rs:43` uses the producer's witness or the earlier set at this key (`stored.rs`, including its set digest; imports have their own proof). `complete.rs:55-134` requires a file state and no unknown, refuses incomplete walks and queued forced work, and does not adopt a foreign failure. A first listing owes that failure a local run. A skipped sibling does not make a failing set a pass. A missing import list bars node:test here and in a container, not pytest or Jest.
2. **The observation still belongs to this target.** Another worktree can replace shared rows after lookup. `dormant.rs:84` copies the witnessed snapshot, not a mixture with newer rows. It checks the destination's own history, the destination key and the continued existence of the run in the writer transaction. `writer.rs:173-201` removes rejected candidates before `plan.rs:227` attaches the selection to accepted ones. A later loss of the backing run is a separate check, not something a read transaction can rule out forever.
3. **Equal keys must mean equal relevant inputs.** `host/mod.rs:188` now admits local pytest and containers, not routed pytest. `complete.rs:136-166` requires a fresh index without unmade inputs and no second local install seen at the environment hash. Local Python separates the portable hash (`squeal-hosts/src/pytest/environment/hash.rs:56`) from selection evidence (`site.rs:132`). Config, arguments, variables, import paths and the install must describe the run that produced the answer. In a container `host/container/discover.rs:49-73` keys the probe digest, plugins and config. `mounted.rs:57` checks captured inputs against **this** mount. It cannot prove that **another** mount had the same bytes. This is where B1 and B2 escape.
4. **No borrowing proof from a later scan.** `plan/evidence.rs:60-89` matches the published selection, not just a key. `confirm.rs:63` and `scan/proof.rs:6` recheck producers; `complete.rs` checks disk and environment again on completion. The engine's lookup-change tests and the live overlap below exercise different parts of this window. Neither can recover a distinction the portable key never held.
5. **Restart is not a run.** `squeal-daemon/src/journal/mod.rs:119-155` reads the ledger, verified local states, shared inputs and debts together, then restores inherited producers separately. `writer.rs:155-166` includes them in the restart candidates. `plan/evidence.rs:100-130` removes owed files and attaches local selection evidence only on a matching listing and key through `stands_at`. `owed.rs:67` and `Inventory::trusted` still reject an incomplete or unknown answer. Containers have no local selection to attach. A container pass surviving restart does not by itself implicate 741.

## Paired reproduction

I used fresh clones for each version and case, each with a private HOME and TMPDIR, `git worktree add -q --detach ../b` at A's commit, and one tracked `test_x.py`. No `inputs` override. The test and project settings were identical in both worktrees. I ignored `.venv/`, `__pycache__/` and `.pytest_cache/`. Both environments were copies of one `uv venv` with pytest 9.2.0. No worktree name in `pyvenv.cfg`.

For Docker I used `python:3.12-slim` (Python 3.12.16) with `pip install pytest` and a copy of the Node executable at `/usr/local/bin/node` for stable. Both mounts used their own absolute worktree paths, not a common `/app`. Both roots had consent for `box` in the private `containers.json`.

```json
{"pytest":[{"name":"app","python":".venv/bin/python","include":["test_*.py"],"container":"box"}],"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false},"complexity":{"enabled":false},"containers":{"box":{"image":"astranode","keyMode":"image-id"}}}
```

Equivalent setup from the fixture parent, after committing the test and config and linking B:

```sh
uv venv --python 3.12 seed
uv pip install --python seed/bin/python pytest==9.2.0
for p in a b; do
  cp -a seed "$p/.venv"
  ln -sfn /usr/local/bin/python3.12 "$p/.venv/bin/python"
  sed -i 's|^home = .*|home = /usr/local/bin|' "$p/.venv/pyvenv.cfg"
done
site=.venv/lib/python3.12/site-packages
```

For each version, `sq` below denotes its absolute CLI command. Direct comparison in A before the first start, then B after the checkpoint:

```sh
direct() { docker run --rm -v "$PWD:$PWD" -w "$PWD" astranode "$PWD/.venv/bin/python" -m pytest -q test_x.py; }
(cd a; direct; sq start; sq run --all --wait 15000)
(cd b; sq start; sq run --all --wait 15000; direct; sq status --wait 5000)
(cd b; sq stop); (cd a; sq stop)
# Candidate controls on the original B1 cfg and B2 fixtures:
(cd b; sq start; sq run --all --wait 12000; sq run --all --force --wait 12000; sq stop)
```

### B1, proven: line endings disappear from the container key

`host/container/probe.py:44-51,64,83,101,136-148` records raw file hashes for mount checks, but replaces CRLF and CR with LF **before** constructing the portable digest. Even `named` receives normalized text. Stable reads the original text (`src/runners/pytest/environment/fingerprint.ts:27-45`) and includes the mounted `pyvenv.cfg` as a file (`adapter-environment.ts:220`). Spec 007 D2 names the bytes of these files. The new admission in `complete.rs:87` makes the difference observable.

Only change B's file: `sed -i 's/$/\r/' b/.venv/pyvenv.cfg`. The test:

```py
import pathlib, sys
def test_x():
    assert b'\r' not in (pathlib.Path(sys.prefix) / 'pyvenv.cfg').read_bytes()
```

A passed directly and on both CLIs. B failed directly. Stable: `0 already current, 1 run now`, exit 1. Rust: `1 already current, 0 run now`, exit 0. Status said two inherited results and no known failures. Restart still exited 0 without running. `--force` ran it and exited 1.

This does not require the test to inspect line endings. I repeated with `import flavour` and `def test_x(): assert flavour.value == 1`. In `site-packages/flavour.py` put `value=1` in A, `value=2` in B, no version change. In three separate pairs use LF in A and CRLF in B for just one of:

- `pyvenv.cfg` as above;
- `site-packages/demo.pth` containing `# installed`;
- `site-packages/pytest-9.2.0.dist-info/direct_url.json` containing `{"url":"file:///opt/pkg","dir_info":{}}`.

In **each** pair A passed. Both direct B runs failed with `assert 2 == 1`. Stable ran B and exited 1. Rust inherited A and exited 0. The unversioned code change alone is a known limit. Here stable distinguished the installations.

**Fix:** preserve the original decoded bytes for these identity fields, independently of any newline conversion needed for parsing. Keep existing path rules. Test LF versus CRLF without a `command =` path, including a `.pth` and a direct URL. Check key migration: an old normalized CRLF result must not become an unquestioned LF pass after the repair.

### B2, proven: an empty `pyvenv.cfg` hides the entire mounted site directory

`host/container/probe.py:61-78` collapses a present empty file to the missing-file case. `if data` skips the venv directories. With Python 3.12 under `-I -S` the probe sees system pytest, so discovery succeeds. The test interpreter without `-S` uses the mounted environment. This is not a same-version package edit.

Use the `flavour` test above and these changes instead of the B1 changes:

```sh
for p in a b; do
  n=1; if [ "$p" = b ]; then n=2; fi
  : > "$p/.venv/pyvenv.cfg"
  printf 'value=%s\n' "$n" > "$p/$site/flavour.py"
  mkdir "$p/$site/flavour-$n.dist-info"
  printf 'Name: flavour\nVersion: %s\n' "$n" > "$p/$site/flavour-$n.dist-info/METADATA"
done
```

In both containers `.venv/bin/python -c 'import sys,flavour; print(sys.prefix,flavour.__file__,flavour.value)'` showed the respective `.venv` and mounted module, values 1 and 2. A passed. Direct B failed. Stable ran B and exited 1. Rust reported `1 already current, 0 run now`, exit 0, again after restart. Forced Rust failed with `assert 2 == 1`.

**Fix:** distinguish missing from empty before selecting site directories. Include the venv site when the marker exists, or refuse to reuse results if discovery cannot establish the active sites. Test with pytest installed both in the image and in the mounted environment. An image without pytest can hide the bug by failing discovery. Recheck old system-only keys too.

## Other independent comparisons

Same sequence without `container` or `containers`, local Python 3.12.3, direct `.venv/bin/python -m pytest -q test_x.py` with the project's flags and environment. I checked checkpoint output and counted `runs` across both worktrees. Stable sometimes retried a failure; the distinction here is whether the file ran at all.

- **Order and restart.** `pick.pth` listed `lib1` then `lib2` under site-packages, each with its own `flavour.py`. With the order reversed only in B, both versions ran B and failed, as did direct B. With the same order, both inherited A and kept it after stopping both and restarting B: one run total. After another stop, reversing B's order made `status --wait 10000` report stale on both. Both ran and failed, as did direct B.
- **Concurrent forced runs and an install change.** Start equal. B inherited. Force B, pause its test after importing `flavour` using a marker in `.venv`, force A in parallel, reverse B's `.pth` order and release B after 250 ms. A exited 0 on both. Rust B exited 1, stable B abandoned the checkpoint with exit 3. Neither gave a pass. After `status --wait 10000`, both B checkpoints failed, and still failed after stopping both and restarting B. Direct B failed.
- **Expected failure becomes real.** A's `@pytest.mark.xfail` assertion xfailed directly. Both CLIs recorded a skip. B had `PYTEST_ADDOPTS=--runxfail`. Both ran B and exited 1, as did direct pytest. Both kept the failure after restart.
- **Skip beside setup failure.** One skipped test plus one fixture asserting false. Direct A and B errored. Both versions ran each worktree, recorded one failure and one skip, then returned 1 without a new run after B restarted.
- **Allowlist.** `env.allowlist=["MODE"]`; assert `MODE == "yes"`. A had `yes`, B `no`. Both ran B, failed as direct pytest did, and kept the failure on restart.
- **Plugin and ancestor.** In one pair use `-p helper` and alter the plugin's autouse fixture in B. In another use `cwd: src`, `python: ../.venv/bin/python`, root `pytest.ini` and change the root `conftest.py` autouse fixture. Both versions ran and failed B in both pairs, matching direct pytest. The ancestor failure also survived restart.
- **Interrupted report.** A passing item then `os._exit(3)` in the second. Direct pytest exited 3. Both CLIs ran in both worktrees and returned unknown, exit 3.
- **No collection.** A file containing only `value=0` gave direct exit 5 in both trees. Rust ran each and returned unknown, exit 3. Stable returned 0 and reused A in B. This difference already appears in A, before takeover. It is not a new false pass from this range.

## Earlier reviews and limits

I read the three earlier files on `origin/main` after the paired runs. In `runner-repairs-736.md` round two, the Windows line-ending check does not establish that line endings alone distinguish two environments. The worktree path can distinguish them independently. I cannot confirm the broader claim that Rust preserves all raw differences. `runner-repairs-736-r3.md`'s equal and changed-package controls without a command line do not test B1 or B2. I would block 736 despite those passes. Its base's formatting failure did not recur here.

`runner-repairs-741.md`'s local restart conclusion fits my runs. The new routed restart test is present in `tests/assembly/remote/routing/capacity/pytest.rs`. I did not verify that lane live. A known untracked change that stable also misses is not a blocker under this brief. I found no separate lost failure or file permanently unable to run. No additional should-fix or nit.

Not tested: full suites, macOS, Podman, a remote machine, an installer update, image rebuilds under `build-content`, process kills during handover, live cleaner races, or performance. The four remaining ignored daemon pruning cases were not run. The writer race and lost-sibling checks above are integration tests, not live cleanup. Before landing, repeat both blockers on real Docker, require ordinary B and direct B to fail together, then check an unchanged healthy pair still shares a pass. No broader scheduler or store change is indicated by these cases.

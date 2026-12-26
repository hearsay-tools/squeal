# Second opinion: 032-736 container repair

**BLOCKED. B1 closed. B2 closed. Two proven blockers in the wider directory scan.**
Reviewed `a08a743a1f26f63033c63f15bf4a47a8d062d34f..13f5e4776aaff9c30584f1f397ca36b25aed2ec4` on 2026-12-26. I found no new wrong pass. I found two ways to stop a project that stable and the base both run. Both went to the coordinator.

## Verification

- Separate clean checkouts on boat.dev, not the findings branch. Before each Docker group `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD; git status --short` printed `13f5e4776aaff9c30584f1f397ca36b25aed2ec4` and `a08a743a1f26f63033c63f15bf4a47a8d062d34f` respectively, no paths. Stable was `git archive squeal--v0.1.812 plugins/claude-code` at `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`. `node --disable-warning=ExperimentalWarning plugins/claude-code/dist/cli/squeal.mjs --version`: `0.1.812`.
- `cd rust; cargo fmt --check` exited 0 on the candidate. `cargo build --locked --release -p squeal-cli; target/release/squeal --version` succeeded for both, `0.2.0-beta.81`. Shared target, separate saved binaries. I cleaned the engine, daemon and CLI packages between builds. Only the candidate contained `squeal-pytest-2`. After two rustup installs collided, I used a fresh toolchain directory and installed once, Cargo 1.100.1.
- In a third checkout of the candidate, `pnpm install --frozen-lockfile && pnpm run lint && pnpm run typecheck && pnpm run build`: exit 0. Lint checked 5,590 files, 3 warnings, 2 infos. Rebuild **not clean**: five plugin CLI bundles and `plugins/codex-runtime/runtime.json` changed, as in the previous review. Neither TypeScript nor those bundles changed in the range.
- Local `squeal checks`: 0 files. `squeal status --wait 60000` naming the three changed Rust-tree paths twice: no verdict, revision 1 not listed after 60.1 s and 60.3 s on the findings branch. No candidate result claimed from this. `gh run list --commit 13f5e4776aaff9c30584f1f397ca36b25aed2ec4 --json workflowName,status,conclusion,databaseId`: `[]`.

Focused tests in the candidate's `rust/`:

```sh
export SQUEAL_NODE=$(which node)
cargo test --release --locked -p squeal-engine --test assembly -- container::digest --test-threads=2
# 10 passed, 0 failed
cargo test --release --locked -p squeal-daemon --features dev-harness --test store_and_engine -- registration::other_runners::refused --test-threads=2
# 10 passed, 0 failed, 1 ignored (paired Node executables)
```

## Four Docker comparisons

Docker 29.7.0, `python:3.12-slim` (3.12.16), `pip install pytest==9.2.0` and Node 24.22.1 in the image. Fresh clone and private HOME and TMPDIR for each pair and CLI. I used the [original fixture and setup](runner-repairs-736-741-astra.md#paired-reproduction), including `git worktree add -q --detach ../b`, a mounted copy of the uv environment with no command line in `pyvenv.cfg`, consent for both roots, lookup-only baseline and `image-id` unless named. `sq` denotes the CLI being checked. Commands on the single-file fixture only:

```sh
direct() { docker run --rm -v "$PWD:$PWD" -w "$PWD" "$image" "$PWD/.venv/bin/python" -m pytest -q test_x.py; }
(cd a; direct; sq start; sq run --all --wait 15000)
(cd b; sq start; sq run --all --wait 15000; direct; sq status --wait 5000)
(cd b; sq stop); (cd a; sq stop)
```

I checked checkpoint counts against `select count(*) from runs` in the fixture store. Below, **shared** means B printed `1 already current, 0 run now`, not just exit 0.

### A. Original failures

In all five pairs direct A and both A checkpoints passed. Direct B failed. **Both CLIs ran B and exited 1** (`0 already current, 1 run now`).

- **B1:** Only B had `sed -i 's/$/\r/' .venv/pyvenv.cfg`. The test read that file as bytes and asserted no CR. Three more pairs checked `flavour.value == 1` with value 2 in B at the same version. Each changed LF to CRLF in just one of `pyvenv.cfg`, `demo.pth` or `pytest-9.2.0.dist-info/direct_url.json`, exactly as before.
- **B2:** `: > .venv/pyvenv.cfg` in both. The mounted site had `flavour-1.dist-info` and value 1 in A, `flavour-2.dist-info` and value 2 in B. The image had its own pytest too.

For the first B1 pair and B2 I stopped both candidate daemons, restarted B, then ran `sq run --all --wait 15000` and `sq run --all --force --wait 12000`. Both retained the failure on restart without running, then failed the forced run.

### B. Editables

I used `pip install --no-deps --target /opt/install -e /opt/outside` in a derivative image with a setuptools `src/flavour.py` module (`value=1`). I copied its `flavour-1.dist-info` and `__editable__.flavour-1.pth` to each mounted 3.12 site. For the last two rows I retargeted the file URL and `.pth` line together. The stage held only `pyproject.toml`. The worktree had its own project and `src/flavour.py`. The test checked the value, or `find_spec('flavour') is None` for the stage.

| Editable and mode | Direct A/B | Stable A/B | Candidate A/B |
|---|---|---|---|
| `/opt/outside`, image-id | 0/0 | 3/3 refused | 3/3 refused |
| `/opt/outside`, build-content | 0/0 | 3/3 refused | 3/3 refused |
| `/opt/stage`, build-content | 0/0 | 0/0 shared | 0/0 shared |
| Each root, `.pth` points to its `src`, image-id | 0/0 | 0/0 shared | 0/0 both ran |

Stable reported an unknown file for the refusals. Rust failed listing, named the distribution and `/opt/outside`, and stored no run. The extra run for the in-tree editable is not a blocker.

### C. Sharing and upgrade

Two identical healthy environments, `def test_x(): assert True`: direct A/B passed. Stable and candidate each ran A and shared in B, one run total. I then stopped A before starting B. Stable to stable and base to base shared. **Base to repaired ran B once**, two runs total. A second `sq run --all --wait 60000` in B ran zero. Direct A/B passed throughout. During compilation the first upgrade checkpoint exceeded 15 s, then status showed all current. I repeated on fresh pairs with `--wait 60000` for the upgrade and base controls. All checkpoints exited 0.

### D. Inactive sibling: two proven blockers

`rust/crates/squeal-engine/src/assembly/host/container/probe.py:201-208` adds **every** `lib/*/site-packages`. Stable `src/runners/pytest/environment/site.ts:34-43` picks `python3.12` from `version_info = 3.12.3`. In these pairs the interpreter uses that site and never imports the 3.11 sibling. For each case add only the indicated files to **both** worktrees, keeping 3.12 intact:

```sh
other=.venv/lib/python3.11/site-packages
mkdir -p "$other"
# R1 only: use the pip output from B, unchanged.
cp -r "$install/flavour-1.dist-info" "$install/__editable__.flavour-1.pth" "$other/"
# R2 only, on a fresh pair without the editable:
printf 'import retired\n' > "$other/setup.pth"
printf 'MAPPING = dict()\n' > "$other/retired.py"
```

Test `import importlib.util` and `def test_x(): assert importlib.util.find_spec('flavour') is None` for R1, `'retired'` for R2. Both used `image-id`. In **each** pair direct A/B passed. Stable and the old release ran A, shared B and returned 0. The candidate returned **3 in A and B, zero runs**, before it could list the file. This breaks 032 D15 exit and lifecycle parity, not merely reuse.

1. **R1, proven:** `probe.py:232,132-133,191-193` refuses `flavour-1.dist-info editable outside worktree: /opt/outside` for the inactive site. Stable `environment/states.ts:113-121` checks the selected site only. Limit admission to applicable sites and test both active and inactive copies of the same editable.
2. **R2, proven:** `probe.py:231,109,20` parses an inactive `.pth` hook. The traceback shows those three frames. `dict()` is valid Python but not a literal for `ast.literal_eval`. Narrowing only the refusal leaves this failure. Feed only Python's sites and the site stable selects into discovery, including `.pth` processing and plugin selection. Do not ignore parse errors on active inputs to fix this. Add the no-editable control above. An ordinary file `.venv/lib/README` alone did not break either CLI.

## Round 8 and limits

I read Round 8 after the four groups. Its active editable rows agree with my refusal checks, but they do not establish parity for the sibling directories. I also compared missing A versus empty B `pyvenv.cfg` (`assert sys.prefix == sys.base_prefix`) and changed only an autouse fixture in `alpha.py` with `[pytest11]`, `Demo = alpha`, `demo = beta`. Direct B and both CLIs failed B in both pairs. With an empty `mark.pth` in A and a dangling symlink in B, `assert path.is_file()` failed directly in B. Stable shared the pass. The candidate ran and failed B.

I found no joined text fields or silent shortening of a successful digest in these cases. `probe.py:235-246` serializes structured values, including null versus empty, before hashing with the new mark. Discovery and the payload both use the probe. I did not verify every migration, the author's mutation tests, an image rebuild that changes outside code, every restart, permission errors, Python 3.14, other platforms, other runners or a full suite. No additional should-fix or nit.

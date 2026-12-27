# Second opinion: 032-736 container repair

**PASS at `ee1de081086b1706a7a19f2678b70853c9f32c05`. No open blockers.** See the [fourth repair](#fourth-repair-2026-12-26) for restored access and the shared limit on loading a known filename.

## First repair, 2026-12-26

**Blocked at `13f5e4776a` by R1 and R2.**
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

## Second repair, 2026-12-26

`13f5e4776aaff9c30584f1f397ca36b25aed2ec4..fa2da906f7f75416cd01e8a9c7ba222239659473`. I sent three reproductions to the coordinator. Under the narrower rule agreed after the runs, I count the imported sibling as blocking. I record the two unusual URLs as limits: I have no evidence a normal installer writes either spelling.

### Verification

- Same boat.dev machine, stable bundle and Docker fixture as above. Before each group `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD; git status --short`: `fa2da906f7f75416cd01e8a9c7ba222239659473`, no paths. The previous release binaries were kept separately. `cd rust; cargo fmt --check; cargo build --locked --release -p squeal-cli; target/release/squeal --version`: exit 0, `0.2.0-beta.81`. The binary contains the new `def stable_folder`.
- `cargo test --release --locked -p squeal-engine --test assembly -- container::digest --test-threads=2`: 16 passed, 0 failed, 0 ignored. In a separate checkout of the head, `pnpm install --frozen-lockfile && pnpm run lint && pnpm run typecheck && pnpm run build`: exit 0, 5,588 files checked, 3 warnings, 2 infos. Same six generated files changed. No TypeScript change in the range.
- `gh run list --commit fa2da906f7f75416cd01e8a9c7ba222239659473 --json workflowName,status,conclusion,databaseId`: `[]`. Local `squeal checks`: 0 files. Two `squeal status --wait 60000` calls on the changed Rust-tree paths timed out after 60.1 s each at revision 3 on the findings branch. No candidate CI or affected verdict claimed.
- Same paired commands as above, with `--wait 60000` for each one-file checkpoint. For every unexpected B pass I also ran `sq run --all --force --wait 60000` in B. For image changes I built a derivative of the editable image with `RUN echo value=2 > /opt/outside/src/flavour.py` and used `docker tag` to replace the original tag after A and before starting B. A separate tag per pair. I fixed a fixture setup typo and reran the active-site control in group 3 on a fresh pair.

### 1. Four previous blockers closed

R1 and R2, exactly the two inactive 3.11 sites above: direct A/B passed, both CLIs ran A and shared B, exit 0, one run total per pair. B1 (all four LF/CRLF pairs) and B2: direct A and both A checkpoints passed. Direct B failed. Stable and Rust ran B and exited 1 in every pair. On the byte-reading B1 pair and B2, restarting Rust retained the failure with zero new runs and forcing B failed again.

### 2. Computed mappings: two shared wrong passes, not blockers

In the active 3.12 site `setup.pth` contained `import custom_hook`. The hand-written import hook below models a computed editable, not a claim about setuptools output. It was identical in A and B. In each case `test_x.py` imported `flavour` and asserted `flavour.value == 1`. Only the target module changed, from `value=1` to `value=2`. Direct A passed and direct B failed in all four cases.

```py
import sys, importlib.util
from pathlib import Path
MAPPING = dict(flavour=str(Path.cwd() / 'custom' / 'flavour.py'))
class Finder:
    @classmethod
    def find_spec(cls, fullname, path=None, target=None):
        if fullname in MAPPING:
            return importlib.util.spec_from_file_location(fullname, MAPPING[fullname])
sys.meta_path.append(Finder)
```

| Target expression inside `str`, key mode | Stable B | Candidate B |
|---|---|---|
| `Path.cwd() / 'custom' / 'flavour.py'`, tracked, image-id | ran, 1 | ran, 1 |
| `Path(__file__).parent / 'custom' / 'flavour.py'`, ignored install, image-id | shared, 0 | shared, 0 |
| `Path('/opt/outside/src') / 'flavour.py'`, build-content | shared, 0 | shared, 0 |
| Same image change, image-id | ran, 1 | ran, 1 |

Every shared 0 here became 1 under force on both versions. No editable `direct_url.json` in these four mounted sites. `probe.py:15-34,116-120` holds the hook text but cannot derive this target. The test run can supply a worktree input. It did not protect a same-version installed module or external image code. This qualifies Round 9's claim about observing changes. It does not show a new discrepancy with stable.

### 3. Lost folder: proven blocker

`probe.py:215-237,249-261` picks the interpreter's sites and stable's one site. `inputs` at lines 121-122 collects `.pth` paths but does not add their directory entries to the digest. A sibling can be **on the import path** even though it is not the interpreter's own site. Round 8 held its version. This head loses it.

Reproduction: a hand-built minimal venv marker enabling system packages and a hand-written `.pth` to reuse pure Python packages from another minor version. These are explicit environment setup steps, not defaults of `uv venv`. The module and version markers below stand in for two package installs. The old 3.11 site has no pytest. Keep pytest in the mounted 3.12 site and in the image. Use `image-id`.

```sh
for p in a b; do
  n=1; if [ "$p" = b ]; then n=2; fi
  echo 'include-system-site-packages = true' > "$p/.venv/pyvenv.cfg"
  echo '../../python3.11/site-packages' > "$p/.venv/lib/python3.12/site-packages/hook.pth"
  d="$p/.venv/lib/python3.11/site-packages"
  mkdir -p "$d/flavour-$n.dist-info"
  echo "value=$n" > "$d/flavour.py"
  printf 'Name: flavour\nVersion: %s\n' "$n" > "$d/flavour-$n.dist-info/METADATA"
done
```

`import flavour` and `def test_x(): assert flavour.value == 1`. Direct A passed, B failed. Stable refused both, exit 3, `pytest is not installed in .venv` (two sites and no version). `13f5e4776a` ran B and exited 1. **This head shared A in B, `1 already current, 0 run now`, exit 0. Forced B exited 1.** Keep sibling names and package evidence in the digest without applying inactive hooks or refusals, or decline reuse when the installation is ambiguous. Test this alongside R1/R2.

Controls with the same module/version change:

- Keep the original uv marker naming 3.12 and use the same `.pth`. Stable **also** shared the wrong pass. Both failed under force. `13f5e4776a` ran B and failed. This variant is a shared limit, not a second blocker.
- With only the system setting and two sites, change the package in the active 3.12 site instead. Rust ran B and failed. Stable again reported no pytest.
- Remove `pyvenv.cfg` and use `sys.path.insert(0, '.venv/lib/python3.12/site-packages')` before the import. With only this site, both ran and failed B. With two sites, insert the 3.11 path instead and put the package there. Stable refused both. Rust and `13f5e4776a` each ran B and failed. Rust recorded two runs already in A in these missing-marker pairs, so this is not proof the portable digest itself distinguishes them.

### Additional refusal checks and Round 9

With the active pip editable from group B, both CLIs refused `file:///opt/outside` under `build-content`. When I changed the marker to name 3.11 and copied the seed packages into that sibling, leaving the editable only in the running 3.12 site, Rust still refused both. Stable ran A and shared a wrong pass in B after the image change. Direct B and forced stable B failed. This supports the stated stricter refusal for a stale version marker.

Two **proven URL limits** at `probe.py:198-205` versus stable `environment/states.ts:239-258`. I edited pip's `direct_url.json` by hand, not its `.pth`. Neither is a normal spelling observed from pip in this review.

1. `file://LOCALHOST/opt/outside`, build-content, image change as above. Node `fileURLToPath` returns `/opt/outside`. Stable and `13f5e4776a` refused both. This head's case-sensitive authority comparison skipped the refusal, ran A and shared its pass in B. Direct B and forced B failed with `assert 2 == 1`. Compare the local hostname case insensitively.
2. `file:///opt%2Foutside`, image-id, unchanged image. Node rejected the encoded slash, so stable ignored the malformed URL. Stable and `a08a743a1f` ran A and shared B, exit 0. Direct A/B passed. Both `13f5e4776a` and this head decoded the slash and refused A/B, exit 3. Match stable's invalid-path handling before unquoting.

I read Round 9 after the three groups. It does not establish safety for a sibling reached through a `.pth`, or for computed targets outside the worktree. I did not repeat the author's mutation tests, all key-mode combinations, the system-install variant, PyPy, conda, Debian-specific layouts, other Python versions or full suites.

## Third repair, 2026-12-26

Reviewed `fa2da906f7f75416cd01e8a9c7ba222239659473..a3ab9477c62229eaf5958cc1447c395f7e04d24f`. The whole range `a08a743a1f..a3ab9477c6` does not pass: it stops a project stable can run.

### Verification

- Before each group on boat.dev, `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD; git status --short`: `a3ab9477c62229eaf5958cc1447c395f7e04d24f`, no paths. Same stable bundle, `--version`: `0.1.812`. `cd rust; cargo fmt --check; cargo build --locked --release -p squeal-cli; target/release/squeal --version`: exit 0, `0.2.0-beta.81`. `grep -aq 'def file_path' target/release/squeal`: exit 0.
- `SQUEAL_NODE=$(which node) cargo test --release --locked -p squeal-engine --test assembly -- container::digest --include-ignored --test-threads=2`: 18 passed, 0 failed, 0 ignored, 582 filtered out. Includes the 35 URL comparisons with Node 24.22.1.
- Separate clean checkout at the same head: `pnpm install --frozen-lockfile && pnpm run lint && pnpm run typecheck && pnpm run build`: exit 0, 5,594 files checked, 3 warnings, 2 infos. Rebuild still changed the same six generated outputs, not the test checkout.
- `gh run list --commit a3ab9477c62229eaf5958cc1447c395f7e04d24f --json workflowName,status,conclusion,databaseId`: `[]`. Local `squeal checks`: 0 files. `squeal status --wait 60000` on the two changed Rust-tree paths twice: no verdict at revision 4 of the findings branch after 60.3 s and 60.1 s. No candidate CI or affected verdict claimed.
- Fresh pairs using the Docker commands above, `--wait 60000` on the one-file fixtures and `docker run --rm --user 1000:1000` for direct pytest to match the runner.

### 1. Imported sibling closed

I repeated the 3.11 package upgrade reached by the handwritten `.pth` above. With only `include-system-site-packages = true` and again with the original 3.12 uv marker, direct A/B exited 0/1 and Rust exited 0/1, **two runs in each store**. Stable still returned 3/3 without the version and shared the wrong pass with it (forced B: 1).

### 2. Controls and one proven blocker

- R1, R2, the empty stage and the healthy equal pair: direct A/B passed. Stable and Rust each ran A and shared B, exit 0. On all four B1 pairs and B2, direct A/B and both CLIs exited 0/1. Restarting Rust on the byte-reading B1 and B2 retained the failure without a new run. Forcing B failed again.
- Keep the 3.12 uv marker and `def test_x(): assert True`. Change only `flavour-1.dist-info` to `flavour-2.dist-info` in the unused 3.11 site, or add an empty 3.11 site in B only. Direct A/B passed. Stable shared B, Rust ran B again and passed. With a regular file or dangling link instead of the folder in B, both shared B successfully.

**Blocker, 032 D15 exit and lifecycle parity:** `rust/crates/squeal-engine/src/assembly/host/container/probe.py:255` now calls `listing` even for an unused site. Another container user can leave a private directory on the bind mount. Keep the same healthy fixture and make only B's leftover as root, with the restrictive umask a build script can set:

```sh
cd b
mkdir -p .venv/lib/python3.11
docker run --rm -v "$PWD:$PWD" -w "$PWD" "$image" sh -c '
  umask 077
  d=.venv/lib/python3.11/site-packages
  mkdir "$d"; cp -r /opt/outside "$d/flavour"'
```

`stat -c '%a %U' .venv/lib/python3.11/site-packages`: `700 root`. `os.listdir` as 1000:1000 in Docker raised `PermissionError: [Errno 13]`. Direct A/B exited 0/0. Stable ran A and shared B. After restarting stable in B, `sq run --all --force --wait 12000` reported `1 test file, 0 already current, 1 run now`, no failures. Rust A passed but B exited **3**, `could not list its test files`, `probe:266`, `folders:255`, `listing:81`, `PermissionError`. No second run. On a fresh pair also doing `chmod 000 .venv/lib/python3.11` in B the outcomes were identical, this time at `listing:80` in `is_dir`.

Handle permission denial at both operations for **optional siblings only**. Keep it distinct from empty and missing directories, do not claim reuse without evidence, and check revalidation when access returns. `mounted.rs` checks a null directory input for absence, not unreadability. Keep active-site errors visible. Add a non-root regression for both modes alongside the imported-sibling case. I sent this blocker to the coordinator.

### 3. File URLs

I hand-edited pip's `direct_url.json` in the active site, leaving its `.pth` pointed at `/opt/outside/src`. I did not see an installer produce these spellings. `node --input-type=module` calling `fileURLToPath` and the paired checkpoints gave:

| URL | Node | Direct A/B | Stable A/B | Rust A/B |
|---|---|---|---|---|
| `file://LOCALHOST/opt/outside` | `/opt/outside` | 0/1 | 3/3 refused | 3/3 refused |
| `file://%6cocaLhost/opt/outside` | `/opt/outside` | 0/1 | 3/3 refused | 3/3 refused |
| `file:///opt/out%73ide` | `/opt/outside` | 0/1 | 3/3 refused | 3/3 refused |
| `file:///opt%2Foutside`, unchanged image, image-id | `ERR_INVALID_FILE_URL_PATH` | 0/0 | 0/0 ran B | 0/0 shared |
| Same encoded slash, changed image | same error | 0/1 | 0/0 shared | 0/0 shared |

Except for the unchanged image, I used the `build-content` tag replacement above. Both CLIs named `/opt/outside` in each refusal. Both failed under force on the last row. This confirms Round 10's known shared wrong pass, not another blocker. I did not repeat the random URL comparison, mutation runs or full suites. No other finding in this delta.

## Fourth repair, 2026-12-26

Reviewed `a3ab9477c62229eaf5958cc1447c395f7e04d24f..ee1de081086b1706a7a19f2678b70853c9f32c05`. The whole range `a08a743a1f..ee1de08108` passes the agreed review bar: no remaining new wrong pass or project stopped that stable runs in the cases checked.

### Verification

- Before each group on boat.dev, `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD; git status --short`: `ee1de081086b1706a7a19f2678b70853c9f32c05`, no paths. Clean again at the end. `cd rust; cargo fmt --check; cargo build --locked --release -p squeal-cli; target/release/squeal --version`: exit 0, `0.2.0-beta.81`. `grep -aq 'def optional(self, base)' target/release/squeal`: exit 0. Same stable bundle, `--version`: `0.1.812`.
- `SQUEAL_NODE=$(which node) cargo test --release --locked -p squeal-engine --test assembly -- container::digest --include-ignored --test-threads=2`: 20 passed, 0 failed, 0 ignored, 582 filtered out. Both `closed` tests ran as uid 1000, not root.
- Separate checkout of the head: `pnpm install --frozen-lockfile && pnpm run lint && pnpm run typecheck && pnpm run build`: exit 0, 5,594 files, 3 warnings, 2 infos. Same six generated files changed in that checkout. No TypeScript change in the range.
- `gh run list --commit ee1de081086b1706a7a19f2678b70853c9f32c05 --json workflowName,status,conclusion,databaseId`: `[]`. Local `squeal checks`: 0 files. Two `squeal status --wait 60000` calls on the three changed Rust-tree paths timed out after 60.1 s and 60.2 s, revision 6 on the findings branch. No candidate CI or affected verdict claimed. No full suites.

### 1. Private leftover closed

Fresh Docker pairs, direct pytest as 1000:1000, same uv marker naming 3.12 and one-file checkpoints as in the third repair. With only B's unused 3.11 site `700 root`, and again with its parent also `000`, direct A/B passed. Stable ran A and shared B. **Rust ran A and B, both passed.** A second `sq run --all --wait 60000` in B and another after stopping both daemons and starting B each gave `1 already current, 0 run now` on both CLIs. Total rows in `runs` stayed at two for Rust, one for stable.

### 2. Restoring access and mode 711

Keep `hook.pth` pointing at `../../python3.11/site-packages`. In B put `flavour.py` with `value=2` and `flavour-2.dist-info` there before closing the folder. The test allows `ModuleNotFoundError` from `import flavour`, otherwise checks `flavour.value == 1`. For the two 711 pairs A had value and version 1 under the same permissions as B. Otherwise A lacked the sibling. I checked `os.access`, `sys.path`, `importlib.util.find_spec` and `import flavour` with the mounted interpreter as 1000:1000. I changed only the indicated mode in B to 755 and immediately ran `sq run --all --wait 60000` in the same daemon, before direct pytest or another import.

| Restricted folder | Import before opening | Rust B before | Rust B after `chmod 755` | Stable B at the failure |
|---|---|---|---|---|
| `site-packages` 700 root | not found | ran, 0 | ran, 1 | shared, 0; forced 1 |
| `python3.11` 000, site readable | not found | ran, 0 | ran, 1 | shared, 0; forced 1 |
| `site-packages` 711 root | on `sys.path`, not found | shared, 0 | ran, 1 | shared, 0; forced 1 |
| `python3.11` 711 root, site readable | imported in A and B | ran, 1 | already readable, no change | shared, 0; forced 1 |

Direct pytest agreed with Rust throughout. Repeating B before opening ran zero. Each opening produced `0 already current, 1 run now`, adding one Rust run. The parent only needs traversal permission for the known `site-packages` child. The ordinary Python 3.12 finder needed to list the site itself.

**Proven shared limit, not a blocker.** `probe.py:85-94,293-294` and Round 11 say Python imports nothing from an unlistable folder. That holds for the ordinary import above, not for a plugin loader given a filename. With `site-packages` 711 root and normal readable files, I repeated the version and value change using this hand-written loader in the test:

```py
root = next(pathlib.Path(p) for p in sys.path if p.endswith('/python3.11/site-packages'))
spec = importlib.util.spec_from_file_location('flavour', root / 'flavour.py')
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)
assert m.value == 1
```

Direct A passed, B failed with `assert 2 == 1`. **Both CLIs shared A's pass twice in B** and failed under `--force`. Neither detected the change. Qualify the claim as ordinary module discovery, not inability to read a known file. This is a custom loader, not a claim about pip or uv.

### 3. Controls

Equal healthy environments, R1, R2 and the empty build stage all passed directly. Both CLIs shared B in each. All four B1 pairs and B2 exited 0/1 directly and on both CLIs. Rust retained the byte-reading B1 and B2 failures after restart with zero new runs and failed again under force.

For the active-site control, B had `include-system-site-packages = true`, `version_info = 3.12.3` and the **3.12** site mode 000. Direct pytest passed using the image install. Rust correctly stopped with exit 3, `probe:282`, `listing:81`, `PermissionError: [Errno 13] Permission denied`. Stable returned 0 but said `start-failed`, `0 test files, 0 already current, 0 run now`, also after restart with force. It did not run B. No further finding. I did not verify Python 3.14, other interpreters or the author's mutations.

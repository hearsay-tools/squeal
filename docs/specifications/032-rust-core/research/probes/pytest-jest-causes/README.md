# Probes: causes of 731, 732, 736 and 737

Throwaway scripts of [pytest-jest-causes.md](../../pytest-jest-causes.md). They run on a boat.dev sandbox, never on the shared host. They use `project.mjs` and `side.mjs` of `bench/runners/`, so all files go into one directory.

Setup on the sandbox, in the home directory: the files of `bench/runners/` and of this directory in `in/`, with `beta.tar.gz` (the release archive of the beta) and `stable.tgz` (`git archive --format=tar.gz squeal--v0.1.812 plugins/claude-code`). Then the part of `bench/runners/sandbox.sh` before `echo READY`, called with `60 pytest docker-pytest`: it installs Node 26.13.0, Vitest 5.0.3, Jest 30.2.0, uv and the image with pytest 9.2.0. Then `mkdir -p results`.

| Script | What it shows |
| --- | --- |
| `die.mjs <stable\|beta> <install> <vitest\|jest\|node-test\|pytest> <out.json> [docker]` | Three test files; the second one kills its process (`MODE=kill`), never ends (`MODE=hang`, limit 12 s) or never ends and Squeal is stopped (`MODE=stop`). It records `run --all`, the status and the store. |
| `two.mjs <stable\|beta> <install> <runner> <files> <out.json> [docker]` | Two worktrees at one commit: the stored keys of both, the results that could be taken over, and what the second one has. `TWEAK` makes the cases where nothing may be taken over. |
| `dyn.mjs <stable\|beta> <install> <test\|conftest\|module\|plain> <out.json>` | Six pytest files with a computed import in one place: which files get a result, and whether an edit to the module it loads is found. |
| `syn.mjs <stable\|beta> <install> <module\|test\|wrong> <out.json> [runner]` | Six files; an edit breaks the syntax of a module or a test file (`wrong`: a wrong value, the control), the next repairs it. It records the hook texts, the status and `run --all`. Up to 2 minutes when no alert comes. |
| `go.sh` | Starts `two.mjs` with a time limit. |

`<install>` is `/home/user/beta` or `/home/user/stable/plugins/claude-code`.

`two.mjs` reads `FILES` (instead of the argument), `LIMIT` (ms to wait for the first worktree) and `TWEAK`:

| `TWEAK` | The second worktree differs by |
| --- | --- |
| `pkg` | one more package in its venv |
| `hidden` | another version of `py/app/m0.py` |
| `data` | another version of a data file that a test only opens |
| `dynamic` | nothing; every second test file loads its module by a computed name |

`die.mjs` with `MODE=stop` reads `ACT`: `stop` (default) or `session-end`.

The changed copies are the source of `squeal--v0.2.0-beta.99`, each built in its own folder and target folder with `cargo build --locked --release -p squeal-cli` (LTO off, 16 codegen units); the binary replaces `bin/squeal` in a copy of the release archive. One change each, under `rust/crates/squeal-engine/src/assembly/`:

| Copy | Change |
| --- | --- |
| without the condition (736) | `complete.rs`: the line `!matches!(self.hosts[part], Host::Js(_)) \|\|` is removed |
| 731 | `host/report.rs`: `if report.failure.is_some()` becomes `if report.failure.is_some() && r.completed.is_empty()` |
| without the mark | `host/graph.rs`: `incomplete.insert(...)` is not called |

None of them is a repair.

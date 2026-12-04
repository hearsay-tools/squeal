# Policy

## When an edit is denied

With policy `interrupt.onRegression` on (the default), the first file edit after a regression is denied once: a check that passed in this worktree, or passed where its result was inherited from, fails now. The denial lists those checks and says the edit was not applied. A failure first observed, from Squeal's run at start or from a test file just written, never denies; it arrives with the next tool call. The same edit can be re-issued; the same regression does not deny twice.

## When Stop keeps you going

`stop.blockOnKnownFailures` and `stop.requireFullSuite` can keep you going at Stop, once per stop. The message names the failures, or the missing full-suite checkpoint. Failures whose re-run is still pending are named as pending, with the revision they last failed at, and do not block.

Stop also waits for the checks of the groups at `"stop"` in `checks`, and for the slow files under `stop.requireSlowSuite`. It keeps you going when one of them fails, or when some are still not current at `stop.slowWaitMs`, at most `stop.maxHolds` times in one turn. Squeal counts these holds from your prompt, not per stop: a Stop after another Squeal message still waits while holds remain. The message names the group and its command, such as `squeal run e2e --wait`; for slow files it names `stop.requireSlowSuite` and `squeal run --slow --wait`.

## Policy keys

`squeal.config.json` at the repository root, committed. Every key is optional; `squeal init` writes only non-default keys (`{}` or `{ "nodeTest": [...] }`).

| Key | Default | Meaning |
| --- | --- | --- |
| `interrupt.onRegression` | `true` | Deny one edit when a check that passed here fails. |
| `stop.blockOnKnownFailures` | `false` | Keep the agent going at Stop while failures exist at the current revision. Failures whose re-run is still pending are named as pending, with the revision they last failed at, and do not block. Blocks once per stop. |
| `stop.requireFullSuite` | `false` | Keep the agent going at Stop until a full-suite run completed at the current revision. Blocks once per stop. |
| `stop.waitMs` | `0` | At Stop, wait this long for pending checks of the current revision. Capped at 1500 ms by the 2 s hook timeout. |
| `stop.requireSlowSuite` | `false` | At Stop, wait for the slow files (see `slow.include`) not current at the current revision, up to `stop.slowWaitMs`. Silent when they pass; keeps the agent going with a slow failure, or at the bound with the files still running and `squeal run --slow --wait`, up to `stop.maxHolds` times in one turn. Until the waiting hook has run once in the worktree (a Codex user trusts it first, with `/hooks`), it does not wait: it keeps the agent going right away while a slow file is not current, up to `stop.maxHolds` times in one turn. At a subagent's Stop it does not wait and keeps the subagent going once. A main agent whose worktree had no revision since its session registered is not held for slow files: a session that changed no file finishes without them. |
| `stop.slowWaitMs` | `120000` | How long Stop waits for the checks it waits for: the slow files under `stop.requireSlowSuite` and the groups at `"stop"` in `checks`. The default covers a small slow file (13 to 28 s from Stop to a result, measured) and a tier of four end-to-end files (63 s at the median, 106 s at p90). Capped at 3540000 (59 minutes) by the waiting hook's one-hour timeout. |
| `stop.maxHolds` | `1` | How many times Stop may keep the agent going in one turn for the checks it waits for (the groups at `"stop"` in `checks`, and the slow files under `stop.requireSlowSuite`): a failure among them, or checks still not current at the bound. At least 1. Squeal counts the holds per session and turn; a turn starts at your prompt, so a Stop after another Squeal message still waits while holds remain. |
| `checks` | `[]` | Check groups, each with the moment it runs at. Each entry has `name` (unique; not `tests` or `slow`), `at` (`"edit"`: after each edit; `"pause"`: when the agent pauses; `"stop"`: as `"pause"`, and Stop waits for the group; `"commit"`: when you commit; `"manual"`: only when you ask, with `squeal run <group>` or `squeal run --all`, and Stop never waits for it) and either `runner` (`"vitest"`, `"nodeTest"` or `"pytest"`), optionally narrowed by `project` (one Vitest project, or one `nodeTest` or `pytest` entry by its `name`) and `tests` (worktree-relative globs), or `lint` (`true`, or a list of `lint.tools` names). Optional: `description` (one line of up to 200 characters that only `squeal checks` prints), `after` (groups this one runs after at its moment), `quietMs` (at `"edit"`, how long after the latest edit it waits), and `limits`: `maxParallel` (the most of its files running at once; see `capacity.groupSlotScope` below), `maxWorkers`, `priority` (`"normal"`, or `"low"` as the slow tier runs) and `deferUnderLoad` (`{ "maxLoadPerCpu": 1.0, "maxDeferMs": 600000 }`). `after`, `quietMs` and `limits` apply to test groups; a lint group has only `name`, `lint`, `at` and `description`, and lints at its moment: at `"pause"` or `"stop"` when the agent pauses (Stop waits for a `"stop"` group and tells its findings), at `"commit"` when you commit, at `"manual"` only on `squeal run <group>`. A group selects among the files its runner already covers and adds none. The first group that selects a file owns it, so put a narrow group above a wide one. A file no group selects keeps today's moment: after each edit, or the slow tier when marked slow. `squeal checks` lists each check with its moment and the command that runs it; `squeal status` prints a line per group that is not all current, for example `e2e: 12 test files; 12 pending, waiting for the agent to pause. ...`, and a `"manual"` group's line says its files wait for `squeal run <group>`; and `squeal status` and your next tool call after a commit carry its report, for example `Commit abc1234: 0 known failures; 1 test file not determined (unstaged changes)`. `squeal run <group> --wait 60000` runs one group now, whatever its moment. A bad entry is left out with a note in `squeal status`; the others are kept. |
| `gate.groups` | `null` | The check groups whose test files `squeal code --base` runs (see `commands.md`), read at the merge base like its other keys. Unset, every test group whose moment is not `"manual"`, so with no `checks` every test file. A list replaces that default; the default groups `tests` and `slow` count. A name that is not a test group there, or a lint group, is a problem on stderr and is dropped. `--group <name>` adds a group for one run. The daemon does not read it. |
| `testCommand.denyWhenCurrent` | `false` | `true` denies once an agent's first test command whose every test file already has a current result; the denial's reason gives those results. |
| `baseline.onStart` | `"lookup-only"` | On daemon start, reuse the results stored at each test file's inputs and run no other test file, except one whose stored result is another worktree's failure: it runs once here, to confirm or clear that failure. Your edits' tests still run. `"lookup-then-run-missing"` also runs every test file without a result at its inputs. |
| `inputs` | `[]` | Extra files (globs) that test files read at runtime and Squeal cannot observe (see `observe.runtimeInputs`), so a change to them re-runs those tests. A list applies to every test file. A map from test-file glob to input globs applies to the matching test files only, for example `{"test/harness/plugin.test.ts": ["plugins/claude-code/dist/**"]}`. Keys and globs match worktree-relative paths from the start of the path to its end: `"plugin.test.ts"` matches only a file at the root, `"**/plugin.test.ts"` one in any directory. A key that matches no test file, or a glob that matches no file, gets a note in `squeal status`. |
| `runtimeFiles` | `[]` | Exact worktree-relative data files whose bytes are rewritten at runtime (such as a test environment descriptor like `.ai/qa/test-env.json`) and should not re-key or invalidate the matching test files: `[{ "project": "e2e", "tests": ["packages/web/e2e/*.e2e.ts"], "paths": [".ai/qa/test-env.json"] }]`. Never declare such files in `inputs`. |
| `observe.runtimeInputs` | `true` | Squeal records the project files each test file reads, stats, lists, loads or executes at run time, in its worker and in every Node process and Worker the test starts (a child started with `env: {}` too), and re-runs the test file when one changes or a listed directory gains or loses a file. A result is stored under a key that includes what its run read. Not seen, so name them in `inputs`: what a non-Node child reads (a shell script's `cat`), native file access (`node:sqlite`), Vitest's own process (`globalSetup`, plugins), gitignored files and files outside the worktree. Only Node processes are observed: Vitest, node:test and Jest workers. A pytest run observes the modules it imports, not the files it opens, so name a file such as `.test.env` in `inputs`; pytest's own config file (such as `setup.cfg`) and `pyvenv.cfg` already key its project. A Jest project's config file, its `preset` and the files its evaluation loads key it too. `false` keys by imports and `inputs` only. |
| `env.allowlist` | `[]` | Environment variables whose values are part of a result's identity. |
| `runner.tierSize` | `4` | Test files per run while an edit's tests are queued. |
| `runner.backlogTierSize` | `200` | Test files per run while only backlog work is queued (the baseline, an environment change, `run --all`), up to 300 s of last known file time or half of `runner.timeoutMs`. An edit cancels such a run; the files it finished keep their results. |
| `runner.timeoutMs` | `600000` | Limit per run; `null` for none. |
| `runner.hostIdleMinutes` | from memory | Minutes with no call after which Squeal closes the process it runs a runner's tests in (the Vitest process, each node:test and pytest process), so an idle worktree holds no memory for them. The next edit starts a new one: a cold start, about 1 s in a small project and longer in a large one, with no test run again because of it. `0` keeps them while the daemon runs. Unset, one minute per 8 GiB of the machine's memory, from 2 to 10. The host config's value wins over this one. A remote's process is not closed this way. |
| `runner.nice` | `10` | The niceness, 0 to 19, that Squeal's test processes and the process that runs them start at, so tests yield the CPU to your own work; `0` runs them at the daemon's own priority, for a machine where results arrive late. Read when the daemon starts. |
| `nodeTest` | `[]` | node:test projects validated beside Vitest. Each entry has `name` (unique), `include` (test-file globs relative to `cwd`, at least one) and optionally `exclude`, `cwd` (relative to the repository root, default the root), `node` (executable path or name, default `node` on the daemon's PATH), `argv` (the flags before `--test`, in order, for example `["--import", "tsx"]`) and `env` (variables merged over the daemon's environment). A bad entry is skipped with a note in `squeal status`; the other projects are kept. |
| `nodeTest[].slow` | `false` | `true` makes every file the entry's `include` lists a slow file (see `slow.include`). |
| `nodeTest[].prepare` | none | A command `squeal code --base` runs before the entry's test files, such as the build they start: `{ "command": ["node", "scripts/build.mjs"], "timeoutSeconds": 600 }`. `command` is an argument list, never a shell string. It runs once, only when a file of the entry is selected, in the entry's `cwd` with its `env`, inside the run's `--timeout` budget; `timeoutSeconds` caps it too. Its output goes to stderr; its exit code and duration go in the report's `runs[].prepare`. It is read at the merge base, so land a new `prepare` before the change that needs it: one the base does not declare does not run, and the entry's files read `incomplete` (`not-prepared`), as they do when it fails or times out. Its success is never evidence: results and coverage come from Squeal's own run of the files. Squeal writes nothing to the project; the command writes what it writes. The daemon does not run an entry that has `prepare`, and notes this once. `pytest` and `jest` entries have no `prepare`: a database, migration or build their tests need is a prerequisite the user runs. |
| `nodeTest[].container` | none | The `containers` target the entry runs in. Absent, it runs on this machine. |
| `pytest` | `[]` | pytest projects validated beside Vitest and node:test. Each entry has `name` (unique), `include` (test-file globs relative to `cwd`, at least one) and optionally `exclude`, `cwd` (relative to the repository root, default the root; pytest runs from here), `python` (an environment directory or interpreter path relative to `cwd`, default `.venv`, then the interpreter `.pdm-python` names; absolute only for an environment outside the worktree), `args` (arguments the project's own pytest command passes that change what runs, for example `["--ds=settings"]`) and `env` (variables merged over the run environment). Squeal never uses an activated `VIRTUAL_ENV` or the `python` on the PATH. A bad entry is skipped with a note in `squeal status`; the other projects are kept. |
| `pytest[].slow` | `false` | `true` makes every file the entry's `include` lists a slow file (see `slow.include`). |
| `pytest[].batchSize` | `5` | Test files per pytest process. A larger batch pays pytest's start-up fewer times; a smaller one shares less session state between files. Squeal runs `runner.tierSize` batches at once. |
| `pytest[].slots` | none | Per-batch slots: `{ "toxParallelEnv": true, "max": 4 }`. `toxParallelEnv` (default `false`) also exports `TOX_PARALLEL_ENV=<slot>` to each batch, for pytest-django's per-process test database. `max` runs at most that many batches at once, slots `1..max`; absent, the tier's concurrency. |
| `pytest[].container` | none | The `containers` target the entry runs in. Absent, it runs on this machine. |
| `jest` | `[]` | Jest projects validated beside the other runners. Each entry has `name` (unique among the projects of every runner) and `config` (worktree-relative: the Jest config file, or a `package.json` with a `jest` key), and optionally `project` (one inline object of `config`'s `projects`: its `displayName`, or `#<index>` among the inline objects), `cwd` (default the config file's directory; Jest runs from here), `include` (test-file globs relative to `cwd` that narrow what Jest lists; default `[]`, every file), `exclude` (default `[]`), `args` (arguments the project's own command passes that change what runs; default `[]`), `env` (merged over the run environment; default `{}`), `slow` (default `false`), `batchSize` (test files per Jest process; default `5`), `warmMemoryLimitMb` (resident MiB above which a warm worker is replaced after its batch; default `min(1024, 10% of memory)`, at least 256) and `container`. A bad entry, or one whose name another project holds, is skipped with a note in `squeal status`; the others are kept. |
| `containers` | `{}` | Named container targets that a `nodeTest`, `pytest` or `jest` entry names with its `container` key: `{ "api": { "image": "app-test:latest" } }`. Each target has `image` (a local image name or tag; Squeal inspects it, never builds or pulls it) and optionally `network` (may hold `{composeProject}`; default Docker's), `workdir` (an absolute path inside the container; default the image's), `keyMode` (`"build-content"`, the default, keys results by the bytes of `dockerfileInputs`; `"image-id"` by the local image ID), `dockerfileInputs` (repository-relative files that key hashes; default `[]`), `dependencyServices` (Compose service names whose image IDs join the key; default `[]`) and `env` (non-secret variables passed in; default `{}`). A declaration grants nothing: Squeal runs a target only when the user allows it in their own `~/.config/squeal/containers.json`. Its shape: `{ "allow": { "/work/app": { "enabled": true, "targets": ["backend"], "composeProject": "app" } } }`, by the repository's root path or a remote URL; `targets` may be `"all"`. A bad target is left out with a note; an entry naming a missing target is skipped. How a target runs: `docker run --pull=never` as the host's user with `HOME=/tmp`, `sleep` in place of the image's entrypoint. Squeal bind-mounts the worktree root at its own host path, its own bundle read-only, and the worktree's cache and log directories; no path is mapped. Each project runs in `<worktree root>/<cwd>`, as on the host, whatever the image's `WORKDIR`. `workdir` only joins the container's launch stamp, so a change starts a new container: Squeal passes no `--workdir`. `{composeProject}` is filled in `network` only, never in `image`, from the user's `composeProject` in `containers.json`; it also narrows the `dependencyServices` lookup to that Compose project. A missing image is refused with a note: build it first (`docker compose build`); `docker compose config --images` names the images. |
| `vitest.excludeProjects` | `[]` | Vitest project names Squeal never runs, for projects the repository's own test script leaves out (a browser e2e project that needs servers booted). Squeal never creates, runs or counts them; `squeal status` names each as not run, and a file only their tests read is uncovered (see `delivery.uncoveredEdits`). Each name is matched as Vitest's `--project` matches it. A name no project has is left out with a note in `squeal status`; the others apply. |
| `vitest.exclude` | `[]` | Globs, worktree-relative, of Vitest test files Squeal does not cover, for tests of a build output Squeal does not produce (an e2e suite over a bundle). Squeal never lists, runs, keys or counts them; `squeal status`, `squeal setup --check` and `squeal checks` name the globs as not covered, so run them yourself. A glob Squeal cannot use is reported in `squeal status`, and then nothing is excluded. |
| `slow.include` | `[]` | Test-file globs, worktree-relative and matched against the test files of every runner; a matching file is a slow file, run apart from edits' tests in the slow tier. A glob Squeal cannot use is left out with a note in `squeal status`; the others are kept. |
| `slow.maxWorkers` | `2` | Workers of one slow run. |
| `slow.maxLoadPerCpu` | `1.0` | The slow tier waits while the one-minute load average per CPU is above this. |
| `slow.maxDeferMs` | `600000` | How long the slow tier waits for the load to drop before it runs a slow file anyway, with a note. |
| `slow.maxParallel` | `4` | The most slow files run at once when the machine is idle (nothing of the edits' or the backlog's running or queued, load below `slow.maxLoadPerCpu`); otherwise one at a time. Also how many slow files the daemons of all worktrees of the repository run at once, or of all of the user's repositories under `capacity.groupSlotScope: "user"`. |
| `slow.rank` | `"tokens"` | How slow files of one class are ordered. `"tokens"`: by how well the revision's changed files match each slow file and its helpers, then by duration. `"duration"`: by duration alone. |
| `slow.trigger` | `"continuous"` | When the slow tier starts. `"continuous"`: once the latest edit's fast tests are done and no edit has come for `slow.quietMs`, whether or not the agent is mid-turn; a slow result arrives with the next tool call. `"idle"`: only when the agent pauses, or no session is registered. Both run on `squeal run --slow`. |
| `slow.quietMs` | `3000` | Under `"continuous"`, how long after the latest edit the slow tier waits before it starts a slow file. |
| `delivery.uncoveredEdits` | `true` | After an edit, the next delivery names the changed code files (`.js`, `.ts`, `.py` and their variants, outside `dist/`) that no test Squeal runs reads, once per file per session or subagent. `false` turns the line off. |
| `daemon.idleExitMinutes` | `60` | The daemon exits after this long with no registered session. |
| `daemon.unusedExitMinutes` | `30` | The daemon exits after this long with a session registered but no edit, run, wait or request; the next hook starts it again. |
| `daemon.maxCommitDaemons` | none | How many commit worktrees, each with the daemon that `squeal status --at <commit> --run` starts there, live at once on this machine (a whole number, at least 1). With none, one per GB of free memory. When they are all live, a new commit's call waits for a place and says so. |
| `watcher.legacy` | `false` | Temporary, to be removed in a later release. `true` makes the daemon on Linux watch every file as well as every directory, as releases before this one did; read when the daemon starts; ignored on macOS and other systems. |
| `node` | `"project"` | Which Node the daemon runs on. `"project"`: the exact version `.node-version` or `.nvmrc` pins, when installed, else the Node of the hook or CLI that starts the daemon. `"session"`: always the latter. Read when the daemon starts. |
| `store.retentionDays` | `7` | Results for file contents no worktree has any more are dropped after this many days. |
| `store.maxSizeMb` | `null` | Size cap of the store; `null` for none. |
| `shared.ref` | `null` | The ref prefix CI publishes results under with `squeal ci publish`, such as `"refs/squeal"`. Set, the daemon fetches the results of the worktree's nearest main commit in the background and imports them. `null` fetches nothing. |
| `shared.lookAgain.everySeconds` | `30` | While the results of the worktree's start point are not on the remote yet, the daemon lists the remote again this often. |
| `shared.lookAgain.forSeconds` | `600` | For how long after the start point moved the daemon keeps looking; `0` looks once per start point. |
| `remote.allowed` | `true` | Whether a user may send this repository's background test runs to a remote host over SSH, which each user names in their own `~/.config/squeal/pools.json` (or the older `remote.json`). `false` forbids remote pools and remote lanes, and `squeal status` says the repository forbids remote runs. A stack that includes a `local` pool still runs through that pool, so `local`'s `maxLeases` and `whenFull` still apply; any other run stays on the user's machine. |
| `requires.commands` | `[]` | Commands the project's tests need on `PATH`, each a name such as `"git"` or `"python3"`, not a path. Squeal looks for them when the daemon starts and when this file changes: a command missing here is named in `squeal status`, as in `tests need python3; not found on PATH here`, and the tests still run. A remote lane looks for them on the remote at each connect: a command missing there refuses that remote with the same text, and its runs go as its `whenLost` says. The value may also be an object of test-file globs, worktree-relative, or `"*"` for every file, to the commands those files need: `{ "packages/web/e2e/*.e2e.ts": ["google-chrome"], "*": ["git"] }`. A `"*"` command works as a command of the list. A glob's command missing on the remote keeps only that glob's files here, the other files go there, and `squeal status` names them, as in `agent37 lacks google-chrome for packages/web/e2e/*.e2e.ts; these files run here; add it to remote.setup`. An entry `{ "command": "google-chrome", "version": "--version" }` also runs the command with that argument here and on the remote at each connect; a different first output line keeps its files here, named. A plain name takes no version check. A command a glob gets after the remote connected is looked for at its next connect; until then its files run here. Whether a test needs the repository's `.git` is `remote.needsRepository`, not a command. A bad entry, or a glob Squeal cannot use, is left out with a note in `squeal status`; the others are kept. |
| `remote.needsRepository` | `[]` | Test-file globs, worktree-relative, of the tests that read the repository itself: its `.git`, as `git rev-parse HEAD`, `git log` or `git ls-files` read it. A remote's tree usually has no `.git`, so these files run here, also when a remote lane is on; every other file may go remote. When the remote's tree is a Git repository whose state is current with this worktree, as a provider can report, they go remote too. A remote run whose failure says the directory is not a Git repository (Git's own `not a git repository` text) is never kept: Squeal runs that file here, and `squeal status` names it with the hint to add it here. A glob Squeal cannot use is left out with a note in `squeal status`; the others are kept. |
| `remote.alwaysLocal` | `[]` | Test-file globs, worktree-relative, of the tests that read this machine itself: its kernel, its processes or its tools, as a test of `/proc` or of `ss` output does. These files always run here, also when a remote lane is on and also when the remote's tree is a Git repository, so a result that holds only for the remote machine never replaces the one here. Unlike `remote.needsRepository`, no condition sends them remote. A glob Squeal cannot use is left out with a note in `squeal status`; the others are kept. |
| `remote.setup` | `null` | A repository-relative path to an executable script, such as `".squeal/remote-setup.sh"`, that prepares each remote machine: it installs the system tools the tests need there. Squeal runs it on the remote, in the worktree's tree there, as the remote login user, after the files arrive and before the dependency install, for at most 15 minutes; its output goes to the daemon log. A mark on the machine holds the SHA-256 of the script's content: a later connect with the same content does not run it again, and an edit runs it again on each machine at its next connect. A script that fails refuses that remote, and `squeal status` names its exit code and its last output lines, as in `remote.setup .squeal/remote-setup.sh failed on vm-1 (exit code 100): E: Unable to locate package google-chrome-stable`; its runs go as `whenLost` says, and Squeal tries again at a later connect. The script is in no result key, so an edit to it keeps every result. A path outside the repository is a note in `squeal status`, and no script runs. |

## Host config

`~/.config/squeal/config.json` (under `$XDG_CONFIG_HOME` when set), per user and never committed: settings of the machine, not of the repository.

| Key | Default | Meaning |
| --- | --- | --- |
| `capacity.groupSlotScope` | `"repository"` | Where `slow.maxParallel` and each check group's `limits.maxParallel` count: `"repository"`, across the worktrees of one repository, so two repositories' slow files may run at once; `"user"`, across every repository of the user, for suites that share fixed ports or a database between repositories. |
| `runner.hostIdleMinutes` | unset | As `runner.hostIdleMinutes` in `squeal.config.json`, for every repository on this machine, since memory belongs to the machine; it wins over the repository's value. |

## Pools and remote runs

`~/.config/squeal/pools.json` (under `$XDG_CONFIG_HOME` when set), per user and never committed, sends one repository's runs to a remote machine, or caps them with a `local` pool. By default that is an SSH host you name, and only background Vitest runs go there (the start and restart baselines and the backlog); `runners` and `lanes` send more, up to every run of every runner. Nothing goes remote until you name a repository here, and a repository's `remote.allowed: false` forbids it.

When `pools.json` does not exist, Squeal reads `~/.config/squeal/remote.json`, the file's older name, with no note, so an existing setup keeps working. When both exist, Squeal reads only `pools.json`, and `squeal status` notes that `remote.json` is ignored. A `pools.json` that is unreadable or not valid JSON is still the one read: Squeal never falls back to `remote.json` then. A Squeal before `pools.json` reads only `remote.json`, so keep that name while such a Squeal shares the machine.

```json
{ "repositories": { "/home/user/app": { "target": "build-box" } } }
```

Each run is one of four lanes: `background` (the baselines and the backlog), `edit` (an edit's tier, a focused tier, a named wait's batch and the tier beside it), `slow` (the slow files) and `group` (another check group's runs, such as `squeal run <check>`). With `"lanes": "all"`, a check you run by name runs on the remote too, so the remote machine needs every tool that check needs. A run whose runner or lane the entry does not name stays on this machine.

| Key | Default | Meaning |
| --- | --- | --- |
| `provider` | `"ssh"` | Where the machine comes from: `"ssh"`, a host you name in `target`; `"command"`, your own commands start and select it (`providerConfig.acquire`); `"agent37"`, Squeal makes an Agent37 instance per worktree; `"proxmox"`, Squeal clones a guest on your own Proxmox VE host from a template, shared in turn by the worktrees of one repository (see "Proxmox VE" below). |
| `target` | required for `"ssh"` | The SSH destination: a `Host` of your ssh config, or `user@host`. Squeal runs your own `ssh` in batch mode with your configuration: a key that needs a passphrase prompt, or an unknown host key, fails with ssh's own text. Only for `"ssh"`; other providers name the machine in `providerConfig`. |
| `providerConfig` | `{}` | The provider's own settings. For `"agent37"`: `template` (`"agent37-base"`), the image the instance starts from, a name optionally pinned as `name@tag`; `sshUser` (unset: `root` for `agent37-ubuntu` or a disk at `/root`, else `node`); `region` (`"eu"`), `type` (`"vm"`), `vcpu` (`4`), `memoryGb` (`8`), `diskGb` (`10`), `autoSleepMinutes` (`10`), and `apiKeyEnv` (`"AGENT37_API_KEY"`), the name of the environment variable that holds the key, never the key; `proxy` and `proxyEnv`, how the API and the SSH tunnel reach Agent37 (see "Proxy" below). With a proxy and no key in `apiKeyEnv`, Squeal sends a placeholder key for a proxy that adds the real one; going direct, a missing key is an error naming `apiKeyEnv`. A changed `template` replaces the instance. For `"proxmox"`: the keys in "Proxmox VE" below. |
| `runners` | `["vitest"]` | The runners whose runs go there: `"all"` or some of `"vitest"`, `"node-test"`, `"pytest"`, `"jest"`. `runner` names one; an entry names `runner` or `runners`, not both. |
| `lanes` | `["background"]` | The lanes that go there: `"all"` or some of `"background"`, `"edit"`, `"slow"`, `"group"`. |
| `planning` | `"remote"` with `edit`, else `"local"` | Where Squeal plans the runs (which test files a change selects, and the test environment): on the remote, so no runner host starts on this machine while the remote is ready, or on this machine. |
| `coverage` | `"remote"` with `edit`, else `"off"` | `"remote"` takes coverage in the remote runs; `"off"` takes none there. |
| `environmentMode` | `"remote-key"` | `"remote-key"` keeps remote results under the remote's own environment (platform, architecture, Node), apart from this machine's results, so a remote of another platform, such as a Linux machine for a macOS laptop, works and its results are never taken for this machine's; `squeal status` names that environment. `"match-local"` keeps a remote result only when the remote's environment equals yours, and shares results with runs here. |
| `listWhenDormant` | `true` | While the remote is dormant (it starts on demand and no test work is owed yet), Squeal lists the worktree's tests on this machine and takes the stored results that are current for its content, with no call to the remote and no test run. `false` lists nothing until the first code edit or `squeal run`. No effect on an entry that starts eager. |
| `whenLost` | `"local"` | When the remote does not answer within its deadline, or is refused: `"local"` runs those files here; `"not-run"` leaves them not run, their checks `unknown`. Squeal tries the remote again later. |
| `node` | `"node"` | Node on the remote, a name on its login `PATH` or a path. Under `"match-local"` its version must equal this worktree's, or the remote is refused. |
| `cache` | `".squeal-remote"` | The remote directory, relative to the remote home or absolute, where Squeal keeps its own copy (`squeal/<version>/`) and one tree per worktree (`squeal/trees/`) with its installed dependencies. Keep it where the host keeps files across a stop and restore: hosts such as boat.dev drop `~/.cache`, and a lost cache means Squeal's copy, the whole tree and the install are sent and made again at the next connect. |

A repository is named by its root path (the main checkout root for linked worktrees) or by one of its remote URLs. At first connect Squeal copies itself to the remote and sends every tracked file and every untracked file git does not ignore, never an ignored one, then installs from the lockfile with the project's package manager, which runs the project's install scripts there. Each edit's changed files follow. A remote result is kept only when the remote's files of the run equal yours before and after the run, and, under `"match-local"`, its environment (Node, platform, installed dependencies, Vitest config) equals yours; a run over different files is sent again and retried once. `squeal status` names the remote: connecting, connected and not yet compared, proven, refused with the difference, or unreachable since a time. Its environment is compared as soon as it connects, so a refusal shows before any run. When only its installed dependencies differ, as after a restore onto a new machine, which changes the installed files' times, the remote installs again once from the lockfile; a difference that remains is refused. `squeal ps` shows each runner host under its daemon, `local` or `remote <target> (ssh)`. A failure a remote produced says so: `squeal status` and `squeal why` name it, as in `recorded 3 min ago on remote vm-1`. The repository's `requires.commands` are looked for on the remote at each connect, and a missing one refuses it; its `remote.alwaysLocal` files never go there, and its `remote.needsRepository` files go there only when the remote's tree is a Git repository current with this worktree.

### Preparing the remote machine

The project owns the system tools its tests need on the remote machine: browsers for browser tests, `ss` and other system commands, Python packages for pytest. Squeal sends the files, installs a missing `pnpm` or `yarn` with the remote's npm, and installs the project's dependencies from the lockfile; on Agent37 it also brings Node. It installs no other system tool. Name a script that installs them in `remote.setup`: Squeal runs it on each remote machine before the dependency install, and again on each machine after the script changes. A tool built into the provider's image, such as the Agent37 `template`, or installed on the SSH host, is there sooner; the script covers what the image lacks. List the commands in `requires.commands`, so a remote without one is refused at connect with its name, before any test fails. Put a command that only some test files need under their glob: a remote without it still runs the other files, and those files run here. `remote.alwaysLocal` is for tests about this machine, such as tests of its own processes or files; it is not a fix for a tool the remote lacks.

Earlier versions of Squeal kept the cache in `".cache"`. A remote that holds `~/.cache/squeal` from an earlier version gets a new copy and tree under `~/.squeal-remote/squeal/` at its next connect; remove `~/.cache/squeal` there, or set `"cache": ".cache"` to keep using it on a host that keeps `~/.cache`.

### Pools: several machines tried in order

A repository can name an ordered list of places instead of one machine: this machine first, then a LAN host, then a cloud machine, for example. Each place is a pool under the top-level `pools`, shared by every repository on this machine; a repository's entry then holds only `stack`, `start`, `whenFull` and `listWhenDormant`.

```json
{
  "pools": {
    "local": { "provider": "local", "maxLeases": 2 },
    "lan-1": { "provider": "ssh", "target": "build-box", "maxLeases": 2 },
    "cloud": { "provider": "agent37", "maxLeases": 6 }
  },
  "repositories": {
    "/home/user/app": { "stack": ["local", "lan-1", "cloud"], "whenFull": "wait" }
  }
}
```

A pool's name is letters, digits, `.`, `_` and `-`, starting with a letter or digit; it appears in `squeal status` and `squeal pools list`.

| Key | Default | Meaning |
| --- | --- | --- |
| `provider` | `"ssh"` | `"local"`, this machine, or `"ssh"`, `"command"`, `"agent37"` or `"proxmox"` as above. A `"local"` pool takes only `provider` and `maxLeases`. Any other pool takes every key of a repository entry above, with the same defaults, except `start` and `listWhenDormant`, which belong to the repository's entry; its `environmentMode` default is its stack's. |
| `maxLeases` | no cap | A whole number of 1 or more: the most worktrees that use the pool at once, counted over every repository on this machine. Each worktree using it holds one lease. An edit to it counts at the next lease taken, also by daemons already running; a lowered cap takes no lease away. |
| `stack` | required | The pool names, tried in order. Every pool of one stack has the same `environmentMode`, and it is `"match-local"` when `local` is in the stack. A pool that sets none takes its stack's default: `"match-local"` when `local` is in the stack, else `"remote-key"`; one pool can so be keyed one way in one repository's stack and the other way in another's. |
| `start` | `"eager"` for a stack of one `ssh` or `command` pool, else `"on-demand"` | `"on-demand"` takes a pool at the first code edit or `squeal run` that owes test work; `"eager"` takes one when the daemon starts. |
| `whenFull` | `"wait"` | What happens when no pool of the stack can be used. |
| `listWhenDormant` | `true` | As for a single-machine entry above. |

Under `start: "on-demand"` a session that owes no test work holds no lease, on any pool, `local` too; under `"eager"` the daemon takes one at its start. When test work is owed, Squeal tries the stack in order and uses the first pool with a free lease that can take the work: a pool whose cap is reached is passed as full, one that does not run every runner the repository uses is passed, and one that does not answer (an unreachable host, a provider out of capacity, a missing API key) is passed as unavailable. The worktree's daemon then stays on that pool until it exits; an outage after that goes as the pool's `whenLost` says. A failing `remote.setup` does not spill to the next pool, and neither does a missing required command or a different environment: the worktree stays on that pool, `squeal status` names the cause, and its runs go as `whenLost` says, so a broken setup is seen rather than hidden behind a cloud machine.

A lease on a `local` or `ssh` pool, or a `command` pool whose machine never sleeps, is held until the daemon exits: when its sessions end, or 30 minutes after its last use by default (`daemon.unusedExitMinutes`). An idle coding session therefore keeps its place for up to that long, and a later worktree starts from the top of the stack once it is free. An `agent37` or `proxmox` pool, or a `command` pool whose machine sleeps when idle, gives its lease back as the machine sleeps; the next run takes a lease on that pool again, and when the pool is full then, `whenFull` decides for that run.

`whenFull` decides when every pool is full, passed or unavailable:

- `"wait"`: the files stay not run, and `squeal status` names the wait and each pool's state, as in `stack dormant: waiting for lease: local 2/2, lan-1 2/2, cloud 6/6`. `squeal run`, a status wait on a path and Stop answer at once from the results Squeal has and name the wait. Squeal looks again every few seconds, runs the owed files as soon as a pool has room, and reports them as any run.
- `"local"`: the files run here, with no lease and no cap beyond this machine's own limits.
- `"not-run"`: the files stay not run, their checks `unknown`; the next code edit or `squeal run` tries the stack again.

`squeal status` names the pool in use, as in `pool local: runs are here (lease 1 of 2)`, or the pools passed and why. `squeal pools list` lists each pool's leases, with the worktree holding each, and its machines. `squeal remote` still works as a deprecated alias of `squeal pools`. On an `ssh` pool with `maxLeases`, the remote host keeps one tree per lease rather than one per worktree. In a repository with `remote.allowed: false`, a stack that includes a `local` pool passes every other pool as forbidden and runs through `local`, so `local`'s `maxLeases` and `whenFull` still apply. An entry without `stack`, or a stack with no `local` pool, runs here, takes no lease and has no cap. An entry without `stack` works as before. An older Squeal ignores a stacked entry and runs here, with no lease and no cap, and reports `pools` as an unknown key; its other entries work as before.

A Squeal before `listWhenDormant` reports it as an unknown key and leaves that entry out, so the worktree runs every test here until its Squeal is updated. It also reads an entry or pool that sets no `environmentMode` as `"match-local"`; set `environmentMode` in the entry to have every version key alike.

### Proxy

The `agent37` and `proxmox` providers reach their API, and Agent37 its SSH tunnel, through any HTTP or HTTPS proxy: a corporate one, a bastion, one that inspects TLS, or one that adds credentials on the way. Two `providerConfig` keys choose it, the same for both:

| Key | Default | Meaning |
| --- | --- | --- |
| `proxy` | unset | Unset or `null`: `HTTPS_PROXY` (or `https_proxy`) in the daemon's environment, unless `NO_PROXY` (or `no_proxy`) names the host. `false`: always direct, whatever the environment says, such as for a Proxmox host on your own network on a machine with a global proxy. An `http:` or `https:` URL, such as `"http://proxy.example:3128"`: that proxy, with `NO_PROXY` ignored. The URL may not carry a user name or password, so no secret goes into `pools.json`; put such a URL in the variable `proxyEnv` names. |
| `proxyEnv` | unset | The name of an environment variable holding the proxy's URL, which may carry a credential, such as `"CORP_PROXY"` for `http://user:password@proxy.example:3128`. `NO_PROXY` is ignored. When the variable is unset or empty, each call fails naming it; Squeal never goes direct or falls back to `HTTPS_PROXY` in its place. Not allowed together with `proxy`. |

Squeal opens an HTTP `CONNECT` tunnel through the proxy and runs TLS to the API inside it, so a Proxmox `tls.fingerprint` is still checked before the token is sent. It sends `Proxy-Authorization: Basic` only from a URL's credential. An `https:` proxy, and the API under the default trust, are trusted through Node's bundled root certificates plus the PEM files `NODE_EXTRA_CA_CERTS` and `SSL_CERT_FILE` name. This is not the operating system's certificate store: if you run Node with `--use-system-ca` or `--use-openssl-ca`, set `SSL_CERT_FILE` to your CA bundle, such as `/etc/ssl/certs/ca-certificates.crt`. Errors name the proxy as `host:port` and a refusal by its status, such as `407`; never its credential, reason text or body. On a call through a proxy, a Proxmox error also leaves out every text the other side sent, since a proxy that inspects TLS may answer in Proxmox's place: it names the method, the path, the status and the kind of failure Squeal recognised, such as `already exists`, and says Proxmox's text is withheld. A direct call keeps Proxmox's own text. A proxy changes how the API is reached, not the machine, so changing it never replaces an instance or a guest. An `http:` API URL, such as a local test server, is always reached directly.

### Proxmox VE

`"provider": "proxmox"` clones a guest from a template on your Proxmox VE host when a worktree first owes test work (`start` is `"on-demand"`), and the worktrees of one repository share it in turn. A new guest is a linked clone named `squeal-<repository hash>-<random>`, in your pool, tagged `squeal`, with `squeal-managed` in its description. Squeal starts it, reads its address from the QEMU guest agent or the container's interfaces, waits for SSH, installs Node of your local version under `~/.local` there when it is missing, and sends the worktree's `.git` and files. When idle, and at the daemon's exit, the guest sleeps (`sleep`); the next run wakes it, reads its address again and reaches it there, so a guest that came back on another DHCP address is found. By default Squeal keeps the newest detached guest for 8 hours (`keep: 1`, `keepHours: 8`) so the next worktree wakes it in seconds instead of cloning; set `keep: 0` to purge a guest as soon as its daemon exits. `squeal pools prune` stops and deletes, with `purge=1`, a guest over `keep` or `keepHours`, and `squeal pools sleep` and `squeal pools list` work with no daemon running. `squeal status`, `squeal ps` and `squeal pools list` name it `proxmox:<pveNode>:<guestType>:<vmid>`, such as `proxmox:pve2:qemu:117`.

```json
{
  "repositories": {
    "/home/user/app": {
      "provider": "proxmox",
      "providerConfig": {
        "apiUrl": "https://pve.example:8006",
        "pveNode": "pve2",
        "tokenId": "squeal@pve!runner",
        "tls": { "caFile": "~/.config/squeal/pve-ca.pem", "serverName": "pve2" },
        "template": 9000,
        "pool": "squeal",
        "sshKeyPath": "~/.ssh/id_ed25519"
      },
      "runners": "all",
      "lanes": "all"
    }
  }
}
```

| Key | Default | Meaning |
| --- | --- | --- |
| `apiUrl` | required | The API's `https:` URL, without a credential, query or fragment, such as `"https://pve.example:8006"`. |
| `pveNode` | required | The Proxmox VE node the guests live on, such as `"pve2"`. |
| `tokenId` | required when going direct | The API token id, `user@realm!name`, such as `"squeal@pve!runner"`. It may be left out when a proxy adds the token: a call through a proxy then sends the placeholder `proxy@pve!placeholder`, and a direct call fails naming `tokenId` before it connects. Required with `"proxy": false`. |
| `tokenSecretEnv` | `"PROXMOX_TOKEN_SECRET"` | The name of the environment variable that holds the token's secret, never the secret. When it is unset or empty, a call through a proxy sends a placeholder secret, and a direct call fails naming the variable. |
| `proxy`, `proxyEnv` | unset: `HTTPS_PROXY` | How the API is reached; see "Proxy" below. SSH to the guest does not use them: it goes to the guest's address, through `sshJumpHost` when set. |
| `tls` | unset: Node's bundled roots plus `NODE_EXTRA_CA_CERTS` and `SSL_CERT_FILE` | How the API's certificate is trusted (unset: as in "Proxy" above, not the operating system's store): `{ "caFile": "<path>", "serverName": "<name>" }`, your node's CA (`/etc/pve/pve-root-ca.pem`) with the name its certificate carries when you dial an address; `{ "fingerprint": "<SHA-256>" }`, the certificate pinned and checked before the token is sent; or `{ "insecure": true }`, no check, which the daemon log names. |
| `guestType` | `"qemu"` | `"qemu"`, a VM, or `"lxc"`, a container. |
| `template` | required | The template's VMID (100 or more) or its name. |
| `pool` | required | The Proxmox VE pool the token is scoped to; every guest goes there. |
| `clone` | `"linked"` | `"linked"`, a clone in about a second that stays on the template's storage, or `"full"`, a full copy. |
| `storage` | unset | The storage of a `"full"` clone, such as `"local-lvm"`; not allowed with `"linked"`. |
| `cores`, `memoryMb`, `diskGb` | the template's | CPU cores, memory in MiB (512 or more) and root disk size in GiB of a new guest; `diskGb` only grows the template's disk. |
| `cpu` | the template's | The VM's CPU model, such as `"host"`; `"qemu"` only. |
| `sshUser` | `"ubuntu"` for `"qemu"`, `"root"` for `"lxc"` | The login on the guest. |
| `sshKeyPath` | unset: your `ssh` default | The private key Squeal's `ssh` uses (`-i`, with `IdentitiesOnly`). |
| `sshPublicKeyPath` | `<sshKeyPath>.pub` when it exists | The public key cloud-init puts on a new VM; `"qemu"` only, since the API cannot put a key into a container. |
| `sshJumpHost` | unset | An SSH destination to jump through (`-J`), such as `"user@bastion"`. |
| `ipFilter` | unset | An IPv4 CIDR, such as `"192.168.1.0/24"`: the guest is reached at its first address inside it. Unset: `net0`'s address, else the first. Loopback, link-local, Docker and bridge addresses are never used. |
| `sleep` | `"hibernate"` for `"qemu"`, `"stop"` for `"lxc"` | How an idle guest sleeps. A VM: `"hibernate"` (to disk; frees its memory and resumes in about 4 s), `"pause"` (keeps its memory), `"shutdown"` or `"stop"`. A container: `"stop"` or `"shutdown"`; it cannot hibernate or pause. |
| `bootstrap` | `"git-bundle"` | `"git-bundle"` makes the guest's tree a Git repository current with the worktree, for `remote.needsRepository` files; `"tree-sync"` sends the files only. |
| `node`, `cache` | `"node"`, `".squeal-remote"` | As `node` and `cache` above. |

Each guest has its own `known_hosts` under Squeal's state directory (`$XDG_STATE_HOME/squeal/known-hosts/`), used with `StrictHostKeyChecking=accept-new` and removed with the guest, so a new guest on a reused address never meets an old key. Squeal also sets `ServerAliveInterval=15` and `ServerAliveCountMax=3`, so a guest that stops answering fails within about 45 s. A slow guest disk is named in `squeal status` and the guest is kept: a replacement clone would land on the same storage.

**The API token.** Make a user and an API token with privilege separation, and grant these privileges and no others:

| Path | Privileges |
| --- | --- |
| `/vms/<template VMID>` | `VM.Clone`, `VM.Audit` |
| `/pool/<pool>` | `VM.Allocate`, `VM.Audit`, `VM.PowerMgmt`, `VM.Config.CPU`, `VM.Config.Memory`, `VM.Config.Disk`, `VM.Config.Options`, `Pool.Audit`; for `"qemu"` also `VM.Config.Cloudinit` and `VM.GuestAgent.Audit` |
| `/storage/<guest storage>` | `Datastore.AllocateSpace`, `Datastore.Audit` |
| `/sdn/zones/<zone>/<bridge>` | `SDN.Use`, for the template's bridge, such as `/sdn/zones/localnetwork/vmbr0` |

Keep the template outside the pool, so the token can clone it but never change or delete it. Squeal reads the secret from `tokenSecretEnv` in the daemon's environment.

**A QEMU template.** An Ubuntu 24.04 cloud image with a cloud-init drive, converted to a template, with `qemu-guest-agent` installed and enabled and the VM's guest agent option on: Squeal reads the VM's address from it, and with it in the image the address appears in about 10 s instead of 50 s. Also install `openssh-server`, `curl`, `git`, `tar`, `xz-utils` and `libatomic1` (Node 25 and later need it), and keep a non-root login, the cloud image's `ubuntu`. Squeal sets each new VM's cloud-init `ciuser` to `sshUser` and its `sshkeys` to the public key (`sshPublicKeyPath`, else `<sshKeyPath>.pub`), so the template needs no key.

**An LXC template.** The API cannot put an SSH key into a cloned container, so bake the public key into the template's `authorized_keys` for the login user. Install `openssh-server`, `curl`, `git`, `tar`, `xz-utils`, `libatomic1` and `ca-certificates`, and set `nesting=1` when tests use Docker. Use a non-root login (`sshUser`): as `root`, tests that check file permissions with `chmod` fail where they pass for a normal user. Two containers cannot be cloned from one template at the same moment; Squeal waits and tries again.

**In a stack.** A `proxmox` pool takes the same keys in `pools`. With `maxLeases`, at most that many worktrees use the pool's guests at once; a worktree that finds the pool full goes on to the next pool, and no guest is cloned beyond the cap. This stack runs the first worktree here, the next on the Proxmox host, two more on Agent37, and makes any further worktree wait:

```json
{
  "pools": {
    "local": { "provider": "local", "maxLeases": 1 },
    "proxmox": {
      "provider": "proxmox",
      "providerConfig": {
        "apiUrl": "https://pve.example:8006",
        "pveNode": "pve2",
        "tokenId": "squeal@pve!runner",
        "tls": { "fingerprint": "<the API certificate's SHA-256>" },
        "template": "ubuntu-2404-squeal",
        "pool": "squeal"
      },
      "runners": "all",
      "lanes": "all",
      "maxLeases": 1
    },
    "agent37": { "provider": "agent37", "runners": "all", "lanes": "all", "maxLeases": 2 }
  },
  "repositories": {
    "/home/user/app": { "stack": ["local", "proxmox", "agent37"], "whenFull": "wait" }
  }
}
```

## Complexity

With `complexity.enabled`, Squeal counts the cyclomatic complexity of each function in the files it sees after each edit, with no test run: ESLint's classic `complexity` rule for `.ts`, `.tsx`, `.mts`, `.cts`, `.js`, `.jsx`, `.mjs` and `.cjs`, radon's for `.py`. A function over `complexity.threshold` fails, and its state is kept as a test's is.

- The session's first message counts the functions over the threshold and never lists them: `Complexity: 62 functions over 20; squeal code lists them.` While the first count runs, it says `Complexity: counting, 340 of 600 files.`
- A function that goes over, or a new one over, arrives with the next tool call after any test failure: `FAIL complexity: selectTier (src/core/scheduler/tiers.ts:120) is 23, over 20 (ESLint rule)`. One that goes back at or under arrives as `PASS complexity: ...`, and a failing one that is removed as `RESOLVED complexity: ... is no longer in the code`. A message lists at most 5 of them and counts the rest: `and 14 more complexity changes; squeal code --changed lists them.` A move or a rename that keeps the function's body says nothing.
- A count that changes while the function stays over says nothing, with two exceptions, each said once. The first edit in a session to a function already over: `STILL FAIL complexity: selectTier (src/core/scheduler/tiers.ts:120) is 23 after the edit; it was already over 20 before it (ESLint rule); Squeal stays quiet about it until it is at or under 20, and squeal code src/core/scheduler/tiers.ts shows its count.` The first edit after a `FAIL` that leaves the function over: `STILL FAIL complexity: selectTier (src/core/scheduler/tiers.ts:120) is 22 after the edit, over 20 (ESLint rule); Squeal stays quiet about it until it is at or under 20, …`. After a `STILL FAIL`, Squeal says nothing more about that function until it is back at or under the threshold, so a later edit that leaves it over is quiet; `squeal code <path>` shows its count at any time.
- Test news can end with a changed standing summary: `Code: 2 functions over 20 that this session was told about; squeal code --told lists them.` It counts functions you heard of as `FAIL` or `STILL FAIL` that still fail, including CRAP and untested functions; functions over since before your session are not in it. It also names changed files that were not judged. Each session gets the line once per change of its counts, thresholds or not-judged files. An unchanged summary stays quiet across test results and a session resume. A recovery without a `Code:` line can leave that earlier summary standing; `squeal code --told` gives the current state. After complexity news alone, `Tests: 3 known failures; squeal status lists them.` comes while tests have known failures.
- A change of the threshold or of the files counted is one line, such as `Complexity threshold is now 15: 117 functions over; squeal code lists them.`
- A file over `complexity.maxFileBytes` is not counted; the first edit to it in a session says so once.
- A complexity failure never denies an edit and never counts in `Known failures`. It keeps you going at Stop only with `complexity.blocking`, and then only for a function that went over since the session started.

| Key | Default | Meaning |
| --- | --- | --- |
| `complexity.enabled` | `true` | Count complexity per function and keep its state. Off, Squeal counts nothing and keeps no code store. |
| `complexity.threshold` | `20` | A function fails when its complexity is above this. |
| `complexity.include` | `["**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs,py}"]` | Globs, worktree-relative, of the files counted. Files under `node_modules` and files git ignores are never counted. Test files are counted, and each test file measures its own callbacks. |
| `complexity.exclude` | `["**/dist/**", "**/build/**", "**/vendor/**", "**/*.min.js"]` | Globs left out of `include`; a project's list replaces the default. |
| `complexity.maxFileBytes` | `524288` | A larger file is not counted, and `squeal code` names it. The line for such a file names this key, as in `src/big.ts is 600 KiB, over the 512 KiB limit (complexity.maxFileBytes); its functions are not counted.` Set a larger value in `squeal.config.json` to count larger files. |
| `complexity.blocking` | `false` | Stop also names each function that went over since the session started, and keeps you going once. A function already over at the session's start never blocks. |

## Coverage

Coverage is on by default. To turn it off, set `"coverage": { "enabled": false }` in `squeal.config.json`. With `coverage.enabled`, Squeal takes coverage in its own Vitest and node:test runs and judges two checks per function beside complexity: CRAP, which is high for a complex function that tests run little, and `untested`, a function no test runs in the test's own process. Without `coverage.children`, a function that only a child process runs reads `untested`; `coverage.children` measures it, or `coverage.exclude` leaves such files out. Switching a check off, or excluding files, drops their states with one line, such as `Coverage checks changed: CRAP off (crap.enabled).` Setting `crap.enabled` or `coverage.untested` while `coverage.enabled` is `false` does nothing, and `squeal status` says so. `squeal code <path>` gives a CRAP it cannot score yet one short reason, as in `CRAP unknown: a test file that loads this file skipped a test`, and `--json` gives it as `crap.reason`; `cause unknown` means Squeal does not know why. A function whose CRAP is not judged yet, such as one an edit just added, reads `CRAP pending:` with what it waits for, as in `CRAP pending: waits for a test file to run; squeal run --all runs it` or `CRAP pending: the coverage step has not judged this file's current bytes yet`, and `--json` gives `crap.outcome` `pending` with that `crap.reason`. A current result for the test files you named does not make CRAP ready: it waits for every test file that loads the file, and then for the coverage step.

| Key | Default | Meaning |
| --- | --- | --- |
| `coverage.enabled` | `true` | Take coverage in Squeal's Vitest and node:test runs and judge the checks below; pytest and Jest runs take none. Needs `complexity.enabled`. Switching it on or off runs each Vitest and node:test test file again once. Off, or with `complexity.enabled` off, `squeal code --base` takes no stored result and runs every selected test file on this machine. |
| `coverage.untested` | `true` | The `untested` check. Needs `coverage.enabled`. |
| `coverage.exclude` | `[]` | Globs, worktree-relative, of files that keep their complexity but get no CRAP or `untested` check. Test helpers shipped inside a package, which only a manual or built-output run uses, are measured as product code: no runner here lists them as tests, and Squeal measures only its own runs. Exclude them explicitly here, with globs that leave product helpers checked. It is also the skip list of `squeal code --base`: a changed function in a matched file reads `skipped` there, keeps its CC check, gets no CRAP, never counts as pass and does not block. List here the files Squeal cannot measure yet, such as browser specs, or, without `coverage.children`, scripts that tests start only as a separate process. A pattern such as `test/**` also skips the test callbacks' CRAP there. |
| `coverage.children` | `false` | Also take coverage in the processes and worker threads a test starts: Squeal points `NODE_V8_COVERAGE` at a directory of the test file's own and reads it when the test file ends. Needs `coverage.enabled`. Coverage is then a lower bound: a process that is killed, outlives its test file or gets an environment without `NODE_V8_COVERAGE` is not counted, and the sources of a bundle with several of them are not read. A child's coverage file over 64 MiB, or one that does not parse, is dropped alone. Tests can see the variable, so a test that starts a process that reads its own coverage, such as a nested Vitest, must remove it. A file that only a child runs gets the test file that starts it as its loader while `observe.runtimeInputs` is on (the default); with it off, such a file reads not measured. Each child process costs about a quarter more CPU. `squeal code --base` reads this key at the merge base. Switching it runs each Vitest and node:test test file again once. |
| `crap.enabled` | `true` | The CRAP check: complexity² × (1 − share of its lines run)³ + complexity. Needs `coverage.enabled`. |
| `crap.threshold` | `30` | A function fails CRAP when its score is above this. |

## Lint

With `lint.enabled`, Squeal runs the project's own linters with the project's own config after each edit, and keeps each file's result per tool as a check: `pass` with no finding, `fail` with at least one warning or error. It runs the project's code, ESLint's plugins among it, so it is off by default. A lint failure never denies an edit and never counts in `Known failures`. A `checks` group with `lint` moves lint to another moment.

| Key | Default | Meaning |
| --- | --- | --- |
| `lint.enabled` | `false` | Run the tools below and keep their state. Off, Squeal loads no linter and keeps no lint store. Independent of `complexity.enabled`. |
| `lint.tools` | `["eslint", "oxlint"]` | The tools `lint.enabled` runs, each only when the project has it installed: ESLint 9 or 10, oxlint 1.65 or later. |
| `lint.include` | `["**"]` | Globs, worktree-relative, that narrow the files the tools' own config lints. The default narrows none. |
| `lint.exclude` | `[]` | Globs left out of `lint.include`. |
| `lint.blocking` | `false` | Stop also names each file that went to `fail` since the session started, and keeps you going once. |

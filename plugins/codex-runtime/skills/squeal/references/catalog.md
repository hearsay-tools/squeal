# Squeal reference

The public commands of `squeal` with their flags, and the settings of `squeal.config.json`, the host config and `pools.json` with their defaults. For the version installed here, `squeal --version` names it and `squeal <command> --help` gives its own help.

## Commands

### `squeal --help`

Prints the usage of every public command; `-h` and `help` work the same. `squeal <command> --help` or `-h` prints only that command's part: a `--help` or `-h` anywhere before `--` is help, and the command itself does not run. Changes nothing.

Example: `squeal --help`

### `squeal --version`

Prints the installed Squeal version; `-v` works the same. Changes nothing.

Example: `squeal --version`

### `squeal status`

Plain `squeal status` reads the worktree’s known failures and outstanding work from the store without a daemon. Name a test file, a directory of tests or a file read by tests for a verdict: exit 0 if all selected files pass, 1 on failure, 3 without a verdict. For a snapshot without requesting a run, omit `--wait` and `--run`.

Example: `squeal status --json src/app.ts`

| Flag | Meaning |
| --- | --- |
| `--full` | Adds the worktree, daemon, inheritance, each file without a result and the notes; with paths, prints the worktree's status first. |
| `--notes` | Same as `--full`, with every note in full. |
| `--json` | Prints a versioned machine-readable payload instead of text; with paths, the files and verdicts are in `selection.testFiles`, and `selection.complete` is false while the list may still grow. |
| `--wait` | In a hooked session, changes arrive at the next tool call. Use `--wait <ms>` when blocked. Without paths, waits for quiet or news; even a timeout can exit 0. With paths, waits for a verdict, can promote queued tests and can wake a remote. Naming a stale or unknown test file directly can request one run at its current inputs if none is queued or claimed. A source path or directory does not request that run. With `--at --run`, the time to wait (default 100000; bare: until done); with `--at` alone, joins what is queued and starts nothing. |
| `--check` | `--check <text>`, repeatable, needs paths: the checks of the named test files whose name holds the text. Without `--wait` shows stored results. With `--wait` can request matching checks first (slow and node:test files run whole). A focused failure exits 1; a focused pass exits 3, not a file verdict. |
| `--at` | `--at <commit>`: each test file's stored result at that commit's key beside its state in the working tree; keys in a temporary checkout and runs nothing. Exit 0 when every file is known on both sides, 3 when one is not or still runs, 2 on a usage or setup error, and also 2 on a clean tree at HEAD. |
| `--run` | With `--at`: queues the selected files without a result, in the commit's own daemon (in a shared worktree at the commit) and in this worktree's daemon, which it starts if none runs. |
| `--all-missing` | With `--at --run`: queues every test file without a result, not only those the diff from the commit selects. |

### `squeal proof`

A red proof for each named test file over committed HEAD: the red side runs the test against older code (`source`) or the older test against current code (`test`, `dependency`); the green side is HEAD. Each side is read from the store first and runs in a temporary checkout only without a result. Exit 0 all proven, 1 not red or not green, 3 unknown, 2 on a usage error.

Example: `squeal proof test/auth.test.ts --base HEAD~1`

| Flag | Meaning |
| --- | --- |
| `--base` | `--base <commit>`, required: the commit whose code or test version forms the red side. |
| `--case` | `--case source\|test\|dependency`: which side takes the older version; default chosen from the diff and the closure. `dependency` needs a condition such as `--env` or `--without`. |
| `--env` | `--env NAME=value` sets, `--env NAME=` unsets a variable on both sides; repeatable. A side under a condition always runs and is never stored. |
| `--without` | `--without <path>` hides a path in the repository or under HOME on both sides; a path under HOME gives the run its own empty HOME. Repeatable. |
| `--home-keep` | `--home-keep <path>` copies that file or folder into the run's own HOME (no links). Repeatable. |
| `--repeat` | `--repeat <n>` (1 to 100): runs red up to n times, to its first failure, and green n times. |
| `--with` | `--with <path>`: another file changed since `--base`, such as a test helper, copied from the test version as test code, with no verdict of its own. Repeatable. |
| `--source` | `--source <path>`: another file changed since `--base`, taken from each side's code version as product code. Repeatable. |
| `--red-error` | `--red-error <text>` accepts as red a failure whose message holds the text. Repeatable. |
| `--timeout` | `--timeout <seconds>`: the budget for the whole proof, checkouts and installs included; default 600. |
| `--json` | Prints the verdicts as machine-readable JSON. |

### `squeal why`

History and provenance of one check, named as in status output (`path > describe > test`) or by any unique part of that name, and the run log holding its console output. Reads only; exit 1 when no check matches.

Example: `squeal why "test/auth.test.ts > login > rejects an expired token"`

| Flag | Meaning |
| --- | --- |
| `--include-logs` | Also prints that run log's lines from the check's test file. |
| `--json` | Prints the history as machine-readable JSON. |

### `squeal failures`

Stored failing results of this worktree, newest first: check, worktree, revision, commit, time, duration and fingerprint; paths select the checks of those test files or of test files below those directories. Reads only.

Example: `squeal failures test/auth --since 2h`

| Flag | Meaning |
| --- | --- |
| `--check` | `--check <text>`: only checks whose name holds the text. Repeatable. |
| `--error` | `--error <text>`: only failures whose error holds the text. Repeatable. |
| `--per-check` | Lists each check once, at its newest failure. |
| `--limit` | `--limit <n>\|all`: lists more than the default 20, or every one. |
| `--all-worktrees` | Lists the failures of every worktree of this repository. |
| `--since` | `--since <duration>`, for example `2h`: only failures in that last period. |
| `--json` | Prints the failures as machine-readable JSON. |

### `squeal code`

Without `--base`, with `complexity.enabled`: every function over the complexity threshold, newest first, with location, complexity and decision points; paths list every function in those files or folders. Reads only. With `--base`, a pre-merge gate that runs tests with coverage, with no daemon, and judges each changed JS or TS function against the CC and CRAP limits: exit 0 pass, 1 violations, 3 incomplete, 2 on a usage or setup error.

Example: `squeal code --base origin/main`

| Flag | Meaning |
| --- | --- |
| `--changed` | Without `--base`: only functions whose state changed since this session registered. |
| `--told` | Without `--base`: the functions this session was told about and the files it changed that are not judged. |
| `--json` | Prints machine-readable JSON; with `--base`, the `squeal-code-gate/1` report. |
| `--base` | `--base <ref>`: judges every function changed since `git merge-base <ref> HEAD`, test callbacks included, against the limits in `squeal.config.json` at that commit; runs the test files that load a changed file and the changed test files, with coverage. |
| `--test` | `--test <file>`, with `--base`: also runs that test file with coverage. Repeatable. |
| `--group` | `--group <name>`, with `--base`: also runs the test files of that check group, beyond every test group not at `manual` (or `gate.groups`). Repeatable. |
| `--narrow` | With `--base`: runs only the narrow set (changed test files, `--test` files, and per changed source its namesake tests, else its direct importers plus the `runner.tierSize` shortest other importers); functions loaded only by files it leaves out stay incomplete. |
| `--timeout` | `--timeout <seconds>`, with `--base`: the limit for the whole run, default 600. |
| `--parts` | `--parts <dir\|file>`, with `--base`: reuses results and coverage for the same bytes from the parts `squeal ci record` wrote, read only. Repeatable. |
| `--exceptions` | `--exceptions <file>`, with `--base`: a `squeal-code-exceptions/1` file of verified entries; a violation an entry covers reads accepted and does not block. |
| `--rerun-stored-failures` | With `--base`: runs again the test files whose stored result is a failure instead of reusing it. |

### `squeal impact`

What edits re-run, from the stores, with no daemon and no test run: each route of each file and test file pair, the re-run seconds by test group and route, the cuts that would save most, and the files by seconds their edits re-ran. Paths show those files in full. Reads only.

Example: `squeal impact src/core/config.ts`

| Flag | Meaning |
| --- | --- |
| `--cut` | `--cut <from>[:<to>]`: simulates removing an import edge or node. Repeatable, combined with the other simulations. |
| `--without-input` | `--without-input <glob>`: simulates removing declared inputs. Repeatable. |
| `--group` | `--group <name>=<moment>`: simulates moving a test group to that moment. Repeatable. |
| `--limit` | `--limit <n>`: lists more than 10 entries per part. |
| `--offset` | `--offset <n>`: skips that many entries (default 0). |
| `--json` | Prints the analysis as machine-readable JSON. |

### `squeal lint`

With `lint.enabled`: every file with ESLint findings, newest first, each finding with its line, severity, rule and message; paths show those files' findings or why they have none. Reads only.

Example: `squeal lint src/app.ts`

| Flag | Meaning |
| --- | --- |
| `--changed` | Lists only the files whose lint state changed since this session registered. |
| `--json` | Prints the findings as machine-readable JSON. |

### `squeal init`

Sets up this repository for a harness: writes `squeal.config.json` and, for Claude Code (the default), the plugin entries in `.claude/settings.json`; for Codex and Antigravity it prints the install steps. Writes files in the repository; `squeal setup --plan` shows the same changes first.

Example: `squeal init --help`

| Flag | Meaning |
| --- | --- |
| `--harness` | `--harness claude-code\|codex\|antigravity`: the harness to set up; default `claude-code`. Antigravity writes nothing under `~/.gemini`. |
| `--print-launcher-config` | With `--harness codex`: prints the hooks and their trust as `thread/start` config for a launcher, instead of the install steps. |
| `--trust` | With `--harness codex`: shows the hooks Codex has not trusted and, after your yes, has Codex trust them. Changes Codex's user configuration. |
| `--yes` | With `--trust`: trusts the hooks without asking. |
| `--block` | `--block <file\|none>`: the instruction file that gets Squeal's block, or none; given once. |
| `--gate` | `--gate <id>=<reword\|keep>`: what to do with an instruction file's gate line. Repeatable. |
| `--slow` | `--slow <glob>`: test files that run in the slow lane. Repeatable. |
| `--input` | `--input <test glob>=<input glob\|none>`: declared inputs of a slow group. Repeatable. |
| `--exclude` | `--exclude <test glob>`: test files left out of the runners' `exclude`. Repeatable; `squeal --help` does not list it. |

### `squeal setup`

Sets this repository up or upgrades its setup: harnesses, runners, instruction files and their Squeal block, gate lines, slow groups and their inputs, then warms up and shows the diff. Asks one question per open choice on a terminal. Writes files in the repository; `--plan` and `--check` do not apply changes, but discovery can run project tools. Exit 1 outside a git worktree, 2 on a usage error.

Example: `squeal setup --plan`

| Flag | Meaning |
| --- | --- |
| `--plan` | Prints what setting up would change, and writes nothing. |
| `--check` | Prints the plan and exits 1 when anything in it is outdated; writes nothing. |
| `--json` | With `--plan` or `--check`: prints the plan as machine-readable JSON. |
| `--yes` | Accepts defaults without asking, including Codex hook trust when prompted. Pass `--no-trust` unless the user explicitly approved trust. |
| `--harness` | `--harness claude-code\|codex\|antigravity\|none`: a harness to set up. Repeatable. |
| `--block` | `--block <file\|none>`: an instruction file that gets Squeal's block, or none. Repeatable. |
| `--gate` | `--gate <id>=<reword\|keep>`: rewords or keeps an instruction file's gate line. Repeatable. |
| `--slow` | `--slow <glob\|none>`: test files that run in the slow lane, or none. Repeatable; a glob that selects no test file is refused. |
| `--input` | `--input <test glob>=<input glob\|none>`: declared inputs of a slow group. Repeatable. |
| `--exclude` | `--exclude <test glob>`: test files left out through the runners' `exclude`, such as build output. Repeatable. |
| `--no-trust` | Does not ask Codex to trust Squeal's hooks. |
| `--no-warmup` | Skips the warm-up run after applying. |
| `--allow-container` | `--allow-container <target>...`: records your consent for Squeal to run tests in those containers; changes nothing else. |
| `--compose-project` | `--compose-project <name>`, with `--allow-container`: the Docker Compose project the targets belong to. |

### `squeal warmup`

Starts the daemon and runs every test file without a current result, which may be the whole suite; prints suggestions that `squeal setup` applies. Exit 0, 1 on known failures, 3 without a verdict.

Example: `squeal warmup --help`

### `squeal start`

Starts this worktree's daemon if none runs (or that of the worktree at the given root), clears the mark `stop --until-start` left, ends every hold of it but a running remote `squeal exec`, and prints status.

Example: `squeal start --help`

### `squeal run`

Asks the daemon for a run: `--all` a full-suite checkpoint, `--fast` or `--slow` one lane, or `<group> [<path>...]` one check group of `squeal.config.json` (named in `squeal checks`; the default is `tests`) now, whatever its moment. Runs tests. With `--wait`: exit 0 all current and passing, 1 with a known failure, 3 without a verdict.

Example: `squeal run tests test/auth.test.ts --wait 60000`

| Flag | Meaning |
| --- | --- |
| `--all` | Requests a full-suite checkpoint: both lanes, fast files first. |
| `--fast` | A checkpoint of the fast lane only, which is not a full-suite checkpoint; `--fast --slow` is `--all`. |
| `--slow` | Runs the slow lane once no fast work is pending; with `--wait`, exit 3 when the wait ends with the request or a slow file pending. |
| `--force` | With `--all` or `--fast`: runs files again even when they have a current result. |
| `--wait` | `--wait [<ms>]`: waits for the results, up to that long when given, then reports status and why it returned; with `--slow`, `<ms>` is required. |
| `--base` | `<group> --base <ref>`: a narrow pre-PR run of the paths changed since `git merge-base <ref> HEAD` plus working-tree edits; reports the selected verdicts and the files left out. |
| `--json` | With `--base`: prints the report as machine-readable JSON. |

### `squeal checks`

The checks this repository defines in `squeal.config.json` and the default ones: for each, its description, what it selects, when it runs, the command that runs it now and its last result. Needs no daemon and reads only.

Example: `squeal checks`

### `squeal retry`

Re-runs each named test file's failure once when it was caused outside the code; once per file, inputs and session, and the FAIL stays counted until a retry passes. For a file without a result, requests one run at those inputs.

Example: `squeal retry test/net.test.ts --reason environment`

| Flag | Meaning |
| --- | --- |
| `--reason` | `--reason load\|environment`, needed for a file with a known failure: `load` waits until the one-minute load average is below the CPU count, `environment` queues at once. |
| `--cancel` | Withdraws a pending retry of the named test files. |

### `squeal export`

Writes this worktree's passing results at its current inputs to one gzipped file, with what another store needs to compute the same inputs; a test file with a failure is left out. Needs no daemon; writes the file.

Example: `squeal export --out results.json.gz`

| Flag | Meaning |
| --- | --- |
| `--out` | `--out <file>`: the file to write; default `squeal-results-<commit8>.json.gz`. |

### `squeal import`

Adds an export's results to this repository's store; a result counts only where this worktree's inputs equal the export's. Prints the results added and each difference of the export's environment from this worktree's. Writes to the store.

Example: `squeal import squeal-results-1a2b3c4d.json.gz --dry-run`

| Flag | Meaning |
| --- | --- |
| `--dry-run` | Prints what would be added and writes nothing. |

### `squeal ci record`

In CI: runs the project's test command, given after `--` and passed on unchanged, and exits with its code; also writes one part per Vitest or `node --test` process with each test file's outcome, checks, duration, observed reads and coverage. Other runners only run. Runs the whole command, so it belongs in CI. For node:test, add Squeal's reporter to the command: `--test-reporter="$SQUEAL_NODE_TEST_REPORTER" --test-reporter-destination=stderr`; those are Node's flags, not Squeal's.

Example: `squeal ci record -- pnpm exec vitest run test/auth.test.ts`

| Flag | Meaning |
| --- | --- |
| `--out` | `--out <dir>`: where the parts go; default `squeal-parts/`. |
| `--shard` | `--shard <i>/<n>`: with `--select`, runs that shard of the manifest's plan; without, only labels the parts as shard i of n of a split the command made itself. |
| `--select` | `--select <manifest>`: the `squeal ci select --out` manifest; Vitest leaves out in process the test files it proves unchanged, never unknown ones. Exit 2 when `--shard`'s count disagrees with it. |
| `--project` | `--project <name>`, with `--select`: the manifest's projects the filter applies to; default all. Repeatable. |

### `squeal ci export`

In CI, after the shards: writes the parts as one export, keyed as a daemon in this checkout would key their commit. Writes the file.

Example: `squeal ci export --parts squeal-parts`

| Flag | Meaning |
| --- | --- |
| `--parts` | `--parts <dir\|file>...`: the parts `squeal ci record` wrote; required unless both `--carry` and `--select` are given. |
| `--out` | `--out <file>`: the export to write; default `squeal-results-<commit8>.json.gz`. |
| `--carry` | `--carry <export>...`: earlier pushes' exports whose verified passes this one carries; marks the export as carried, which `squeal import`, `ci publish` and `ci proof` refuse. |
| `--select` | `--select <manifest>`: the plan of the selected run the parts come from; marks the export as carried. |
| `--with-input-hashes` | Attaches the input hashes a later carry needs; on a full run it does not mark the export as carried. |

### `squeal ci publish`

In CI, in the export job: pushes the export as `<shared.ref>/<commit>` (default `refs/squeal`) to `origin` and deletes the refs beyond the newest main commits. Writes to the remote repository, so it belongs in CI only.

Example: `squeal ci publish --help`

| Flag | Meaning |
| --- | --- |
| `--keep` | `--keep <n>`: how many newest main commits keep their ref; default 100. |

### `squeal ci proof`

In CI: whether the head commit has the tree of the first `--against` commit that passed the full suite, apart from ignored paths; never `squeal.config.json`, a path inputs declare or one an export's tests read. Reads only unless `--github-output`. Exit 0 either way (1 with `--exit-code` when not proven), 2 on a usage error.

Example: `squeal ci proof --against origin/main`

| Flag | Meaning |
| --- | --- |
| `--head` | `--head <commit>`: the commit to prove; default `HEAD`. |
| `--against` | `--against <commit>...`, required: the candidate commits, in order. |
| `--ignore` | `--ignore <glob>...`: more paths to leave out, beside `ci.proof.ignore`. |
| `--no-config-ignore` | Leaves `ci.proof.ignore` out. |
| `--export` | `--export <file\|ref>...`: exports whose tests' reads are never ignored. |
| `--json` | Prints the proof as machine-readable JSON. |
| `--github-output` | Also appends the result to `$GITHUB_OUTPUT`. |
| `--exit-code` | Exits 1 when the tree is not proven. |

### `squeal ci select`

In CI, before the test shards: which test files a commit must run per project, from the export of the nearest main commit or `--export`, with git alone, and a duration-balanced shard plan for one runner. Whatever it cannot prove unchanged runs; a full plan names its reason. Reads only unless `--out` or `--github-output` writes a file. Exit 0 on any plan, 2 on a usage error.

Example: `squeal ci select --base origin/main --shards 4`

| Flag | Meaning |
| --- | --- |
| `--base` | `--base <ref>`: the main branch whose nearest exported commit is compared; default `origin/$GITHUB_BASE_REF`, else `origin/HEAD`. |
| `--to` | `--to <commit>`: the commit to plan for; default `HEAD`. |
| `--export` | `--export <file\|ref>`: an export to compare with instead of the one under `shared.ref`. Repeatable. |
| `--runner` | `--runner <name>`: the runner to plan for. |
| `--project` | `--project <name>`: a project to plan for. Repeatable. |
| `--target-node` | `--target-node <ver>`: the Node version the shards run on. |
| `--target-platform` | `--target-platform <os>`: the platform the shards run on. |
| `--target-arch` | `--target-arch <arch>`: the CPU architecture the shards run on. |
| `--match-runner-env` | Takes the target Node, platform and architecture not given by `--target-*` from the machine running `ci select`, instead of the Node version the repository pins. |
| `--format` | `--format json\|list\|args`: the printed plan's form; `list` and `args` serve runners other than Vitest, and `args` refuses `--runner vitest`. |
| `-z` | With `--format list` or `args`: separates the paths with NUL bytes. |
| `--relative-to-cwd` | With `--format list` and a plan of one project: prints the paths relative to that project's test directory. |
| `--out` | `--out <file>`: writes the printed plan to that file instead of standard output; in the default `json` format, the manifest `squeal ci record --select` reads. |
| `--shards` | `--shards <n>`: a fixed shard count; exit 2 when the plan holds more than one runner. |
| `--target-seconds` | `--target-seconds <s>`: the shard count that brings each shard near that duration. |
| `--max-shards` | `--max-shards <n>`, with `--target-seconds`: the largest shard count; default 8. |
| `--shard` | `--shard <i>/<n>`: prints only that shard's files; exit 2 when the plan holds more than one runner. |
| `--github-output` | Also appends the plan's summary (`full`, `selected_count`, `shard_count`, `matrix`, `export_commits`) to `$GITHUB_OUTPUT`; exit 2 when the plan holds more than one runner. |

### `squeal ps`

Every Squeal daemon of this user on this host, with its test processes, their CPU and memory over 2 s, the host's totals, and what should not be up, each with the command that would end it. Reads only. Exit 0, 1 with a flag, 3 on a platform other than Linux and macOS.

Example: `squeal ps --repo`

| Flag | Meaning |
| --- | --- |
| `--repo` | Lists this repository's daemons only. |
| `--full` | Adds each test's child processes. |
| `--json` | Prints the processes as machine-readable JSON. |
| `--locks` | On Linux: lists who holds or waits for each store's write lock, instead of the processes; not with `--full`. |

### `squeal stop`

Stops this worktree's daemon (or that of the worktree at the given root); a hook starts one again at the next edit. Plain `stop` never stops commit daemons.

Example: `squeal stop --help`

| Flag | Meaning |
| --- | --- |
| `--until-start` | No edit or Git operation starts a daemon again until `squeal start`. |
| `--at` | `--at <commit>`, alone: stops the commit daemon at that commit and removes its worktree. |

### `squeal hold`

Runs the command after `--`, with its own arguments passed unchanged, while this worktree's validation is on hold: the daemon cancels the runs it can, starts none, and queues each edit until the command exits or the hold ends. Always runs here, after one permit of the host pool (waits at most 120 s, then exits 125); exits with the command's code.

Example: `squeal hold --max 30m -- pnpm run build`

| Flag | Meaning |
| --- | --- |
| `--max` | `--max <duration>`: ends the hold after that long even if the command still runs; default `3h`. |

### `squeal exec`

Runs the command after `--`, with its own arguments passed unchanged, with validation on hold, where `pools.json` places this worktree, and stores nothing: in a remote pool over ssh in the synced remote tree (git-ignored files are not synced), otherwise here as `squeal hold`. Exits with the command's code, 125 when it did not start.

Example: `squeal exec -- pnpm exec vitest run test/api.test.ts`

| Flag | Meaning |
| --- | --- |
| `--max` | `--max <duration>`: ends the hold after that long; default `3h`. |

### `squeal pools list`

The pools of `pools.json` with their leases, and the remote machines the remote lanes acquired: id, provider, status, worktree and whether it still exists, last use. Reads only.

Example: `squeal pools list`

| Flag | Meaning |
| --- | --- |
| `--json` | Prints the pools and machines as machine-readable JSON. |

### `squeal pools sleep`

Asks the provider to put this worktree's remote machine, or that of the worktree at the given path, to sleep now; a running daemon's lane wakes it at its next remote run. Acts on a remote machine.

Example: `squeal pools sleep --help`

### `squeal pools prune`

Can delete remote machines. Releases eligible dedicated machines whose worktree is gone or that have been unused for `deleteUnusedHours`. Shared machines are pruned when unleased and over `keep` or past `keepHours`, not just because a worktree disappeared. Preview first.

Example: `squeal pools prune --dry-run`

| Flag | Meaning |
| --- | --- |
| `--dry-run` | Shows what would be released without releasing it. |

### `squeal remove`

Takes Squeal out of this repository: stops every worktree's daemon and deletes the store and temp directories, so every stored result is lost. Does not ask first.

Example: `squeal remove --help`

| Flag | Meaning |
| --- | --- |
| `--config` | Also deletes `squeal.config.json`. |

### `squeal update`

Updates the Squeal plugin in every harness that has it to one version, the fixed Codex plugin's runtime, and the launcher `install.sh` put on the PATH. Downloads and installs software.

Example: `squeal update --help`

## Repository settings

`squeal.config.json` at the repository root: this repository's checks and policy.

| Setting | Default | Meaning |
| --- | --- | --- |
| `interrupt.onRegression` | `true` | After a check that passed here starts failing, deny the agent's next file edit once so it sees the regression. |
| `testCommand.denyWhenCurrent` | `false` | Deny an agent's test command once when every test file it names already has a current result; the denial carries those results. |
| `stop.blockOnKnownFailures` | `false` | Keep the agent going once per Stop while known failures exist at the current revision. |
| `stop.requireFullSuite` | `false` | Keep the agent going once per Stop until a full-suite checkpoint has completed at the current revision. |
| `stop.waitMs` | `0` | Milliseconds Stop waits for pending fast checks of the current revision before it answers. |
| `stop.requireSlowSuite` | `false` | At Stop, wait for slow files that are not current at this revision, then hold the agent naming those still running. |
| `stop.slowWaitMs` | `120000` | Milliseconds Stop waits for slow files and `stop` check groups before it holds the agent; at most 3540000. |
| `stop.maxHolds` | `1` | How many times Stop may hold the agent in one turn for the checks it requires; a positive integer. |
| `checks` | `[]` | Named check groups, each a test group (`runner`) or a lint group (`lint`) with a moment; a bad group is a problem and is left out, and checks no group owns stay in the default groups `tests` and `slow`. |
| `checks[].name` | required | The group's unique name of letters, digits, `-` and `_`, used by `squeal run <group>` and `after`; never `tests` or `slow`. |
| `checks[].at` | required | When the group runs on its own: `edit`, `pause`, `stop`, `commit` or `manual` (only when asked for). |
| `checks[].description` | none | What the group is for, one line of at most 200 characters, shown by `squeal checks`. |
| `checks[].runner` | required for a test group | The runner of a test group: `vitest`, `nodeTest` or `pytest`; a group has `runner` or `lint`, never both. |
| `checks[].project` | none | Test groups only: one Vitest project, or one `nodeTest` or `pytest` entry, by name; absent means every project of the runner. |
| `checks[].tests` | none | Test groups only: worktree-relative test-file globs that narrow the selection; absent means every file of the runner or project. |
| `checks[].lint` | required for a lint group | Makes a lint group: `true` for every tool, or a non-empty array of `eslint` and `oxlint` that `lint.tools` runs; lint runs only with `lint.enabled`. |
| `checks[].after` | none | Test groups only: names of groups this group follows at its moment. |
| `checks[].quietMs` | none | Test groups only, at `edit`: milliseconds the latest revision must be quiet before the group starts; absent means 0. |
| `checks[].limits` | none | Test groups only: resource limits for the group's runs; every key is optional and an absent key is no limit. |
| `checks[].limits.maxParallel` | none | The most of the group's files running at once across every worktree of the user; a positive integer. |
| `checks[].limits.maxWorkers` | none | Workers inside one run of the group; a positive integer. |
| `checks[].limits.priority` | none | `normal`, the default, or `low`, which runs the group's processes under `nice` 10 and `ionice -c 3`. |
| `checks[].limits.deferUnderLoad` | none | Defers the group's runs while the machine is loaded, as the slow tier does; an empty object takes the slow defaults. |
| `checks[].limits.deferUnderLoad.maxLoadPerCpu` | none | One-minute load average per CPU above which a run waits; a number above 0, absent means 1.0. |
| `checks[].limits.deferUnderLoad.maxDeferMs` | none | Milliseconds a run waits at most before it starts anyway; absent means 600000. |
| `baseline.onStart` | `"lookup-only"` | What a daemon does at start: `lookup-only` reuses stored results, `lookup-then-run-missing` also runs files with no stored result. |
| `inputs` | `[]` | Extra input globs Squeal cannot observe: an array for every test file, or an object from test-file glob to input globs; `!` globs exclude. |
| `runtimeFiles` | `[]` | Exact data files tests rewrite at run time whose bytes do not change matching tests' results, so a rewrite does not re-key them; never list them in `inputs`. |
| `runtimeFiles[].project` | required | The project whose test files the rule applies to, by name. |
| `runtimeFiles[].tests` | required | Non-empty array of test-file globs the rule applies to; no `!` globs. |
| `runtimeFiles[].paths` | required | Non-empty array of worktree-relative data file paths those tests rewrite. |
| `runtimeFiles[].createdByRun` | none | `true` when the test run itself creates the paths: a missing one is keyed as present and checked at the run's end; absent means false. |
| `observe.runtimeInputs` | `true` | Record the files each test reads, spawns or loads at run time as its inputs; `false` keys by static imports and `inputs` alone. |
| `env.allowlist` | `[]` | Names of environment variables whose values join the result keys. |
| `runner.tierSize` | `4` | Test files per edit tier; a positive integer. |
| `runner.backlogTierSize` | `200` | Test files per run while only backlog work is queued; a positive integer. |
| `runner.timeoutMs` | `600000` | Milliseconds one test run may take before it is stopped; `null` for no limit. |
| `runner.hostIdleMinutes` | `null` | Whole minutes with no call after which a local runner host closes; `0` keeps hosts up; `null` derives 2 to 10 from total memory; the host config's value wins. |
| `runner.nice` | `10` | Niceness, an integer from 0 to 19, that test processes start at; `0` keeps the daemon's priority. Read when the daemon starts. |
| `nodeTest` | `[]` | `node:test` projects; a bad entry is a problem and that project is skipped. |
| `nodeTest[].name` | required | The project's name, unique among `nodeTest` entries; a `jest` project may not reuse it. |
| `nodeTest[].cwd` | none | Directory the project runs from, relative to the worktree root; absent means the root. |
| `nodeTest[].node` | none | Node executable path or name; absent means the `node` on the daemon's PATH. |
| `nodeTest[].argv` | `[]` | Flags before `--test`, in order, such as `--import` and `tsx`. |
| `nodeTest[].env` | `{}` | Variables merged over the daemon's environment, an object from name to string. |
| `nodeTest[].include` | required | Non-empty array of test-file globs relative to `cwd`. |
| `nodeTest[].exclude` | none | Globs relative to `cwd` removed from `include`. |
| `nodeTest[].slow` | none | `true` makes every file `include` lists a slow file; absent means false. |
| `nodeTest[].prepare` | none | A command `squeal code --base` runs before the project's first selected file; the daemon does not open a project that has one. |
| `nodeTest[].prepare.command` | required | The command as an argument list, executable first, never a shell string. |
| `nodeTest[].prepare.timeoutSeconds` | none | Seconds the command may take, a positive number; absent, the gate's own budget caps it. |
| `nodeTest[].container` | none | Name of a `containers` target the project runs in; absent means this machine. |
| `pytest` | `[]` | pytest projects; a bad entry is a problem and that project is skipped. |
| `pytest[].name` | required | The project's name, unique among `pytest` entries; a `jest` project may not reuse it. |
| `pytest[].cwd` | none | Directory pytest runs from, relative to the worktree root; absent means the root. |
| `pytest[].python` | none | Environment directory or interpreter path relative to `cwd`, inside the worktree, or absolute for an environment outside it; absent means `.venv`, then `.pdm-python`. |
| `pytest[].args` | `[]` | Arguments the project's own command passes that change results, such as `--ds=settings`. |
| `pytest[].env` | `{}` | Variables merged over the run environment, an object from name to string. |
| `pytest[].include` | required | Non-empty array of test-file globs relative to `cwd`. |
| `pytest[].exclude` | none | Globs relative to `cwd` removed from `include`. |
| `pytest[].slow` | none | `true` makes every file `include` lists a slow file; absent means false. |
| `pytest[].batchSize` | none | Test files per pytest process, a positive integer; absent means 5. |
| `pytest[].slots` | none | Per-batch slots: each batch runs with its slot number in `SQUEAL_WORKTREE_SLOT`; takes only `toxParallelEnv` and `max`. |
| `pytest[].slots.toxParallelEnv` | none | `true` also exports the slot as `TOX_PARALLEL_ENV`, for pytest-django's test database; absent means false. |
| `pytest[].slots.max` | none | At most this many batches at once, slots 1 to `max`; absent means the tier's concurrency. |
| `pytest[].container` | none | Name of a `containers` target the project runs in; absent means this machine. |
| `jest` | `[]` | Jest projects by config file; a bad entry, or one whose name another project holds, is a problem and that project is skipped. |
| `jest[].name` | required | The project's name, unique among the repository's projects of every runner. |
| `jest[].config` | required | Worktree-relative Jest config file (`.js`, `.ts`, `.mjs`, `.cjs`, `.mts`, `.cts`, `.json`) or a `package.json` with a `jest` key. |
| `jest[].project` | none | One inline project of the config's `projects` array: its unique `displayName`, or `#` and its 0-based index; absent means the config itself. |
| `jest[].cwd` | none | Directory Jest runs from, relative to the worktree root; absent means the config file's directory. |
| `jest[].include` | `[]` | Test-file globs relative to `cwd` that narrow what Jest lists; empty means every file Jest lists. |
| `jest[].exclude` | `[]` | Globs relative to `cwd` removed from what Jest lists. |
| `jest[].args` | `[]` | Arguments the project's own command passes that change results. |
| `jest[].env` | `{}` | Variables merged over the run environment, an object from name to string. |
| `jest[].slow` | none | `true` makes every file the project lists a slow file; absent means false. |
| `jest[].batchSize` | none | Test files per Jest process, a positive integer; absent means 5. |
| `jest[].warmMemoryLimitMb` | none | Resident MiB above which a warm Jest worker is replaced after its batch; absent means 10% of memory, from 256 to 1024. |
| `jest[].container` | none | Name of a `containers` target the project runs in; absent means this machine. |
| `containers` | `{}` | Container targets by name, which a project names with `container`; a declaration grants nothing until the user runs `squeal setup --allow-container` with the name. |
| `containers.<name>.image` | required | Local image name or tag; Squeal inspects it and never builds or pulls it. |
| `containers.<name>.network` | none | Docker network, which may hold `{composeProject}`; absent means Docker's default. |
| `containers.<name>.workdir` | none | Absolute POSIX path inside the container, such as `/app`; absent means the image's own. |
| `containers.<name>.keyMode` | `"build-content"` | How results are keyed: `build-content` hashes `dockerfileInputs`, `image-id` pins the local image ID. |
| `containers.<name>.dockerfileInputs` | `[]` | Repository-relative files the `build-content` key hashes. |
| `containers.<name>.dependencyServices` | `[]` | Compose service names whose image IDs join the key when they run. |
| `containers.<name>.env` | `{}` | Extra non-secret variables passed into the container, an object from name to string. |
| `vitest.excludeProjects` | `[]` | Vitest project names Squeal never runs, keys or counts; a name no project has is a problem. |
| `vitest.exclude` | `[]` | Worktree-relative Vitest test-file globs Squeal never lists, runs, keys or counts. |
| `slow.include` | `[]` | Test-file globs whose files are slow, across every runner; a glob that does not compile is left out. |
| `slow.rank` | `"tokens"` | Order of slow files: `tokens` by how well they match the changed files, then duration; `duration` by duration alone. |
| `slow.trigger` | `"continuous"` | When the slow tier starts: `continuous` once fast work is done and the revision is `quietMs` old, `idle` once every agent pauses. |
| `slow.quietMs` | `3000` | Milliseconds the latest revision must be quiet before a continuous slow tier starts. |
| `slow.maxWorkers` | `2` | Workers of one slow run; a positive integer. |
| `slow.maxParallel` | `4` | Slow files one slow tier runs at once when the machine is idle, also the user's slots for slow work; a positive integer. |
| `slow.maxLoadPerCpu` | `1` | One-minute load average per CPU above which slow runs are deferred; a number above 0. |
| `slow.maxDeferMs` | `600000` | Milliseconds a slow file is deferred under load at most before it runs anyway. |
| `delivery.uncoveredEdits` | `true` | After an edit, name the changed code files that no test Squeal runs reads, once per file per session. |
| `daemon.idleExitMinutes` | `60` | Minutes with no registered session after which a daemon exits; with no group at `edit` or `pause` and this unset, the lesser of it and `unusedExitMinutes`. |
| `daemon.unusedExitMinutes` | `30` | Minutes a daemon with a registered session but no edit, run, wait or request stays up; unset with no group at `edit` or `pause`, 2. |
| `daemon.maxCommitDaemons` | automatic | The most commit worktrees with daemons for `squeal status --at --run` on this machine, a positive integer; unset or `null` allows one per GB of free memory. |
| `store.retentionDays` | `7` | Days to keep results and logs of file contents no worktree holds any more; a number of at least 0. |
| `store.maxSizeMb` | `null` | Store size cap in MB, a number above 0; `null` for no cap. |
| `ci.proof.ignore` | `[]` | Ordered globs `squeal ci proof` ignores when it compares trees; a later `!` glob restores paths. |
| `complexity.enabled` | `true` | Count function complexity; coverage checks need it too. |
| `complexity.threshold` | `20` | Cyclomatic complexity above which a function is reported; a positive integer. |
| `complexity.include` | `["**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs,py}"]` | Files to count; `node_modules` and Git-ignored files are never counted. |
| `complexity.exclude` | `["**/dist/**","**/build/**","**/vendor/**","**/*.min.js"]` | Files not counted; a value replaces the default list. |
| `complexity.maxFileBytes` | `524288` | Files larger than this many bytes are skipped and named in `squeal code`. |
| `complexity.blocking` | `false` | Hold Stop once for functions that went over the threshold during the session. |
| `coverage.enabled` | `true` | Take V8 coverage in Vitest, Jest and `node:test`, not pytest; changing it invalidates those results. |
| `coverage.untested` | `true` | Report functions no test runs, when coverage is on. |
| `coverage.exclude` | `[]` | Files skipped by the CRAP and untested checks; complexity still counts them. |
| `coverage.children` | `false` | Also cover child Node processes and workers in Vitest and `node:test`. |
| `crap.enabled` | `true` | Check complexity weighted by uncovered lines; needs coverage. |
| `crap.threshold` | `30` | CRAP score above which a function is reported; a number above 0. |
| `lint.enabled` | `false` | Run lint, including lint check groups; `squeal lint` shows the findings. |
| `lint.tools` | `["eslint","oxlint"]` | Tools Squeal runs when installed: `eslint`, `oxlint` or both. |
| `lint.include` | `["**"]` | Globs of files the lint tools check. |
| `lint.exclude` | `[]` | Globs of files excluded from lint. |
| `lint.blocking` | `false` | Hold Stop once for files whose lint state turned failing during the session. |
| `shared.ref` | `null` | Ref prefix under which CI publishes results to reuse, such as `refs/squeal`, outside `refs/heads`, `refs/tags` and `refs/remotes`; `null` turns it off. |
| `shared.lookAgain.everySeconds` | `30` | Seconds between looks for CI results that are missing, a whole number of at least 1. |
| `shared.lookAgain.forSeconds` | `600` | Seconds to keep looking after the start point moves; `0` looks once. |
| `requires.commands` | `[]` | Commands the tests need on `PATH` here and on remotes: an array of names, or an object from test-file glob (`*` for every file) to a list of names or command objects. |
| `requires.commands.<glob>[].command` | required | The command's name as `PATH` finds it, such as `git`; with no directory, space or leading `-`. |
| `requires.commands.<glob>[].version` | none | An argument, such as `--version`, whose first output line must match here and on the remote. |
| `remote.allowed` | `true` | `false` keeps every run of this repository on the user's machine. |
| `remote.needsRepository` | `[]` | Test-file globs that read the repository itself and so always run here. |
| `remote.alwaysLocal` | `[]` | Test-file globs that read this machine itself (kernel, processes, tools) and always run here. |
| `remote.ignoredInputs` | `"here"` | A test file whose proof names a Git-ignored local input, which is never synced: `here` runs it on this machine, `refuse` refuses it. |
| `remote.setup` | `null` | Repository-relative path to a script that prepares each remote machine; `null` for none. |
| `gate.groups` | `null` | Check-group names `squeal code --base` covers; `null` means every test group that is not `manual`. |
| `node` | `"project"` | Which Node the daemon runs on: `project` uses the repository's pinned version when installed, `session` the Node that starts it. |
| `watcher.legacy` | off | `true` makes the daemon on Linux watch every file as well as every directory; read when the daemon starts; ignored elsewhere. |

## Host settings

`~/.config/squeal/config.json`, or `$XDG_CONFIG_HOME/squeal/config.json` when `XDG_CONFIG_HOME` is an absolute path: this machine's settings for every repository.

| Setting | Default | Meaning |
| --- | --- | --- |
| `capacity.hostSlots` | automatic | Test slots for this user on this machine, a positive integer; defaults to the CPU count minus one, at least 1, and is cut to the CPU count. |
| `capacity.projects` | `{}` | Per-repository caps across its worktrees: an object from the absolute path of a repository's main checkout to its entry; the host cap still applies. |
| `capacity.projects.<path>.slots` | required | The repository's slot cap, a positive integer; two spellings of one path keep the lower cap. |
| `capacity.groupSlotScope` | `"repository"` | Scope of `slow.maxParallel` and a check group's `maxParallel`: `repository`, or `user` across every repository on the machine. |
| `capacity.backgroundShare` | `0.75` | Busy CPU share, from 0 to 1, above which baseline and backlog work yields; edit tiers and named waits are outside it. |
| `runner.hostIdleMinutes` | `null` | Whole minutes with no call after which a local runner host closes, `0` for never; a value overrides the repository's setting, `null` leaves it. |

## Pool settings

`pools.json` beside the host settings: the remote machines tests may run on. Ask the user before enabling remote execution: it transfers files, provisions machines and can incur billing.

| Setting | Default | Meaning |
| --- | --- | --- |
| `pools` | `{}` | Named pools shared by every repository on this machine, in the user's `pools.json` (`$XDG_CONFIG_HOME/squeal/pools.json`, default `~/.config/squeal/pools.json`; `remote.json`, its former name, is read only when `pools.json` is absent). An object from pool name to pool. A bad pool is reported as a problem and left out; the others are kept. |
| `pools.<name>` | none | A dynamic key, not a setting: the pool's name. It starts with a letter or digit and holds only letters, digits, `.`, `_` and `-`; it appears in status lines and remote tree names. A `local` pool takes only `provider` and `maxLeases`; a remote pool takes the other `pools.<name>` keys too. |
| `pools.<name>.provider` | `"ssh"` | `local` (this machine) or a remote provider: `ssh`, `command`, `agent37` or `proxmox`. |
| `pools.<name>.maxLeases` | no cap | The most worktrees that hold the pool at once, counted over every repository on the host: a whole number of 1 or more. Read from the file again at each claim; a lowered cap refuses new claims and takes no lease away. |
| `pools.<name>.providerConfig` | none | Remote pools: the provider's own settings as an object, merged over the pool's `node`, `cache` and, for `ssh`, `target`; its values win. The keys per provider are the `providerConfig` entries below. |
| `pools.<name>.target` | required for ssh | `ssh` pools only, and required there: the SSH destination, a `Host` of your ssh config or `user@host`. Other providers name their machine in `providerConfig`. |
| `pools.<name>.runner` | none | An alias of `runners` that names one runner, such as `vitest`. An entry may not name both. |
| `pools.<name>.runners` | `["vitest"]` | The runners whose tiers go remote: `all`, or a non-empty array of `vitest`, `node-test`, `pytest` and `jest`. |
| `pools.<name>.lanes` | `["background"]` | The tiers the pool runs: `all`, or a non-empty array of `background` (start and restart baselines and the backlog), `edit` (runs after edits), `slow` (slow test files) and `group` (check group runs). |
| `pools.<name>.planning` | remote when lanes includes edit, else local | Where test files are listed and planned: `local` or `remote`. |
| `pools.<name>.coverage` | remote when lanes includes edit, else off | Where coverage is mapped: `off` or `remote`. |
| `pools.<name>.environmentMode` | match-local in a stack with a local pool, else remote-key | How results are keyed: `match-local` needs the remote environment to equal this machine's and shares its keys; `remote-key` keys results by the remote's own environment, for a different platform or Node patch. The pools of one stack must agree, and a stack with a `local` pool needs `match-local`. |
| `pools.<name>.idleSleepMinutes` | 5 for a machine that sleeps on idle, else 0 | Minutes with no run or edit after which the lane closes its SSH channels and, on a machine that sleeps on idle, puts it to sleep. A number of 0 or more; 0 never. |
| `pools.<name>.deleteUnusedHours` | none | An alias of `keepHours`; `keepHours` wins when both are set, with a note. |
| `pools.<name>.keep` | `1` | The most unleased shareable machines kept per provider, repository and template: a whole number of 0 or more. |
| `pools.<name>.keepHours` | `8` | The hours an unleased machine is kept before the prune deletes it: a number of 0 or more; 0 never deletes by age. |
| `pools.<name>.diskCheck` | enabled, 10 ms, onSlowDisk by provider | The disk write check made at connect: an object of `enabled`, `maxWriteMs` and `onSlowDisk`, each optional. |
| `pools.<name>.diskCheck.enabled` | `true` | Whether the connect-time disk check runs: true or false. |
| `pools.<name>.diskCheck.maxWriteMs` | `10` | The write time in milliseconds above which the disk counts as slow: a positive number. |
| `pools.<name>.diskCheck.onSlowDisk` | refuse for agent37, else warn | What a slow disk does: `warn` keeps the machine and says so, `refuse` refuses it. |
| `pools.<name>.whenLost` | `"local"` | What the pool's runs do when its host is lost or hung: `local` runs them on this machine, `not-run` leaves them unrun. |
| `pools.<name>.node` | `"node"` | The Node command on the remote: `node` on the login's `PATH`, or a path. |
| `pools.<name>.cache` | `".squeal-remote"` | The remote cache directory, relative to the remote home or absolute; Squeal's part is `squeal/` in it. |
| `pools.<name>.providerConfig.node` | the pool's node | Every remote provider: the Node command on the remote, over the pool's `node`. |
| `pools.<name>.providerConfig.cache` | the pool's cache | Every remote provider: the remote cache directory, over the pool's `cache`. |
| `pools.<ssh-pool>.providerConfig.target` | the pool's target | The SSH destination, over the pool's `target`. |
| `pools.<ssh-pool>.providerConfig.args` | none | Extra ssh flags placed before the destination: an array of strings. |
| `pools.<command-pool>.providerConfig.acquire` | required | Your script that provides a machine, as an argument list such as `["lan-up"]`. Use an executable on PATH or an absolute path. There is no shell expansion. Its last output line is one JSON object: `v` 1, `id`, `destination`, and optionally `sshArgs`, `node`, `cache`, the capability flags `hasGitRepository`, `sleepOnIdle` and `ephemeralHostKey`, and `state`. |
| `pools.<command-pool>.providerConfig.wake` | none | The argument list that wakes the machine; the hook gets its id and state, and the worktree, as `SQUEAL_*` environment variables. |
| `pools.<command-pool>.providerConfig.sleep` | none | The argument list that puts the machine to sleep. |
| `pools.<command-pool>.providerConfig.release` | none | The argument list that releases the machine for good. |
| `pools.<command-pool>.providerConfig.timeoutMs` | 120000 for acquire and wake, 30000 for sleep and release | Each hook's deadline in milliseconds: a positive number. |
| `pools.<agent37-pool>.providerConfig.region` | `"eu"` | The Agent37 region: `eu`, `us` or `ap-south`. |
| `pools.<agent37-pool>.providerConfig.type` | `"vm"` | The instance type: `vm`, `performance` or `default`; `default` (gVisor) runs only in `us`. |
| `pools.<agent37-pool>.providerConfig.vcpu` | `4` | Virtual CPUs: a positive integer. |
| `pools.<agent37-pool>.providerConfig.memoryGb` | `8` | Memory in GB: a positive integer. |
| `pools.<agent37-pool>.providerConfig.diskGb` | `10` | Disk in GB: a positive integer. |
| `pools.<agent37-pool>.providerConfig.autoSleepMinutes` | `10` | Agent37's own idle sleep, behind the pool's `idleSleepMinutes`: whole minutes from 5 to 1440. |
| `pools.<agent37-pool>.providerConfig.apiKeyEnv` | `"AGENT37_API_KEY"` | The name of the environment variable that holds the API key, never the key itself. |
| `pools.<agent37-pool>.providerConfig.sshKeyPath` | ssh's own keys | The SSH private key for the instance, passed to ssh with `IdentitiesOnly`. |
| `pools.<agent37-pool>.providerConfig.bootstrap` | `"git-bundle"` | How the repository reaches the machine: `git-bundle` sends a bundle of `HEAD` and tags and fills `.git`; `tree-sync` sends the working tree only, with no `.git` there. |
| `pools.<agent37-pool>.providerConfig.apiBaseUrl` | `"https://api.agent37.com"` | The Agent37 API: an http or https URL with no credential. |
| `pools.<agent37-pool>.providerConfig.tunnelHostTemplate` | `"{id}-22022.agent37.app"` | The SSH tunnel host, a host name holding `{id}` for the instance id. |
| `pools.<agent37-pool>.providerConfig.template` | `"agent37-base"` | The system or workspace template, optionally pinned as `name@tag`. |
| `pools.<agent37-pool>.providerConfig.sshUser` | root for agent37-ubuntu or a /root disk, else node | The SSH login name. |
| `pools.<agent37-pool>.providerConfig.proxy` | the environment's proxy | The proxy for the API and the tunnel: `false` connects directly, an http or https URL with no credential is the proxy; unset or `null` follows the environment. Not with `proxyEnv`. |
| `pools.<agent37-pool>.providerConfig.proxyEnv` | none | The name of an environment variable that holds the proxy URL, read at each call; an unset variable fails the call instead of connecting directly. Not with `proxy`. |
| `pools.<proxmox-pool>.providerConfig.apiUrl` | required | The Proxmox VE API: an https URL with no credential, query or fragment, such as `https://pve.example:8006`. |
| `pools.<proxmox-pool>.providerConfig.pveNode` | required | The Proxmox VE node name, such as `pve2`. |
| `pools.<proxmox-pool>.providerConfig.tokenId` | none | The API token id, such as `squeal@pve!runner`. It may be left to an injecting proxy, except with `proxy` set to `false`. `null` on an optional proxmox key means unset. |
| `pools.<proxmox-pool>.providerConfig.tokenSecretEnv` | `"PROXMOX_TOKEN_SECRET"` | The name of the environment variable that holds the token secret, never the secret itself. |
| `pools.<proxmox-pool>.providerConfig.proxy` | the environment's proxy | The proxy for the API: `false` connects directly, an http or https URL with no credential is the proxy; unset or `null` follows the environment. Not with `proxyEnv`. |
| `pools.<proxmox-pool>.providerConfig.proxyEnv` | none | The name of an environment variable that holds the proxy URL for the API, read at each call; an unset variable fails the call. Not with `proxy`. |
| `pools.<proxmox-pool>.providerConfig.tls` | the system's trusted certificates | How the API certificate is trusted: exactly one of `{ "caFile", "serverName"? }`, `{ "fingerprint" }` or `{ "insecure": true }`. |
| `pools.<proxmox-pool>.providerConfig.tls.caFile` | none | A CA certificate file to trust; `~` is expanded. |
| `pools.<proxmox-pool>.providerConfig.tls.serverName` | the apiUrl host | The host name the certificate must name, beside `caFile` only, such as `pve2`. |
| `pools.<proxmox-pool>.providerConfig.tls.fingerprint` | none | The certificate's SHA-256 fingerprint: 64 hex digits, colons allowed. |
| `pools.<proxmox-pool>.providerConfig.tls.insecure` | none | `true` skips certificate checks; no other value. |
| `pools.<proxmox-pool>.providerConfig.guestType` | `"qemu"` | The guest: `qemu` (a VM) or `lxc` (a container). |
| `pools.<proxmox-pool>.providerConfig.template` | required | The template to clone: its VMID (100 or more) or its name. |
| `pools.<proxmox-pool>.providerConfig.pool` | required | The Proxmox VE pool the token is scoped to, such as `squeal`. |
| `pools.<proxmox-pool>.providerConfig.clone` | `"linked"` | `linked` or `full` clone. |
| `pools.<proxmox-pool>.providerConfig.storage` | the template's storage | The storage of a `full` clone, such as `local-lvm`; a linked clone stays on its template's storage. |
| `pools.<proxmox-pool>.providerConfig.cores` | the template's | CPU cores: a positive integer. |
| `pools.<proxmox-pool>.providerConfig.memoryMb` | the template's | Memory in MB: an integer of 512 or more. |
| `pools.<proxmox-pool>.providerConfig.diskGb` | the template's | Disk in GB: a positive integer. |
| `pools.<proxmox-pool>.providerConfig.cpu` | the template's | The CPU model, such as `host`; `qemu` only. |
| `pools.<proxmox-pool>.providerConfig.sshUser` | ubuntu for qemu, root for lxc | The SSH login name. |
| `pools.<proxmox-pool>.providerConfig.sshKeyPath` | ssh's own keys | The SSH private key path; `~` is expanded. |
| `pools.<proxmox-pool>.providerConfig.sshPublicKeyPath` | none | The public key put into a `qemu` clone; for `lxc`, bake the key into the template instead. |
| `pools.<proxmox-pool>.providerConfig.sshJumpHost` | none | An SSH jump host, such as `user@bastion`. |
| `pools.<proxmox-pool>.providerConfig.ipFilter` | none | An IPv4 CIDR the guest's address must fall in, such as `192.168.1.0/24`. |
| `pools.<proxmox-pool>.providerConfig.sleep` | hibernate for qemu, stop for lxc | How the guest sleeps: `hibernate`, `pause`, `stop` or `shutdown` for `qemu`; `stop` or `shutdown` for `lxc`. |
| `pools.<proxmox-pool>.providerConfig.bootstrap` | `"git-bundle"` | How the repository reaches the guest: `git-bundle` sends a bundle of `HEAD` and tags and fills `.git`; `tree-sync` sends the working tree only. |
| `repositories` | `{}` | Per repository: which pools run its tests. An object from repository key to entry; a bad entry is reported as a problem and left out. |
| `repositories.<key>` | none | A dynamic key, not a setting: the repository's root path (as `realpath` gives it) or one of its remote URLs; the root is tried first. An entry with `stack` is a stacked entry and takes only `stack`, `start`, `whenFull` and `listWhenDormant`. Any other entry is a legacy entry, one unnamed remote pool with no cap: it takes the remote `pools.<name>` keys except `maxLeases`, plus `start` and `listWhenDormant`. |
| `repositories.<key>.stack` | required | A stacked entry's pool names, tried in order: a non-empty array, no name twice, each a pool `pools` kept. |
| `repositories.<key>.start` | eager for one ssh or command pool, else on-demand | When the remote starts: `eager` at the daemon's start, `on-demand` at the first test work owed. A pool does not take it. |
| `repositories.<key>.whenFull` | `"wait"` | A stacked entry's answer when every pool is full: `wait` for a lease, `local` runs here uncapped, `not-run` leaves the files unknown until the next code edit or run. |
| `repositories.<key>.listWhenDormant` | `true` | Whether a dormant worktree lists its test files on this machine before its remote starts; no effect when it starts eager. A pool does not take it. |

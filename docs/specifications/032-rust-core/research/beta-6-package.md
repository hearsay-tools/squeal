# Beta.6: the installed Linux x64 package

2026-12-21, 14:17 to 14:28 UTC. Brief: `tasks/beta-6.md`, row 423, with
the setup of [beta-5-remote-ssh.md](beta-5-remote-ssh.md). No product
change. Node 26.13.0 only: the 22.19 installer and updater tests are the
coordinator's.

## Verdict

The staged package installed over a real stable 0.1.812 layout and ran
every SSH step correctly with 9 and 62 readers. It recorded the automatic
failure before any wait or run, and both installed hook wrappers delivered
it. Both rollback paths, `install.sh --rollback` and `squeal update
--rollback`, put the stable launcher, the plugin's launchers and its
`hooks/hooks.json` back byte for byte. The installed `squeal ci record` and
`ci export` exported a node:test file once its files were older than the
2 s settle window. No correctness failure was found. The points to know
are under "Findings": rollback keeps the bundle tree and its record, and
leaves empty directories. A switch needs `--yes` without a terminal.

## What was tested

| Item | Value |
| --- | --- |
| Commit | `6378196b5242b0ba42ef7d002fd2c4943b010198` (`release/0.2.0-beta.6`), read with `GIT_NO_REPLACE_OBJECTS=1`, not this checkout's HEAD |
| Package | `gh run download 50820239486 -n squeal-linux-x64` after `Bundle (linux-x64)` succeeded (workflow "Rust release bundles"). The other platforms were not waited for |
| Descriptor | version `0.2.0-beta.6`, tag `squeal--v0.2.0-beta.6`, `x86_64-unknown-linux-musl`, commit as above |
| Archive | sha256 `8209fda43bb40a0f71026803db2d70d80dd3c86af19f72e98e5d10c077fec418`, 16,214,225 bytes. Equal to the descriptor on this host and in the sandbox, and `install.sh` checked it again |
| Binary | sha256 `f3a649bcf1dcccc176d0e6ee46f31518fda9e2f5c12473f1bae1779a1f979e38`, 38,032,856 bytes, as installed under `versions/0.2.0-beta.6/bin/squeal` |
| Installer | `git show 6378196b:install.sh`, sha256 `e2e809ebf1dc76ac53aaaa26b59af98adf573f101898e2538d8e729de3af5abf` |
| `squeal --version` | `0.2.0-beta.6` through the installed launcher |

## Setup

- **Sandbox.** One new boat.dev `--no-env` sandbox, `default` type, 4
  vCPU, BogoMIPS 8583.8 (the 9950X class). No account secret, credential
  or SSH agent reached it. Nothing on this host changed. It was deleted
  afterwards. Claude Code, Codex, Pi, OpenCode and agy are installed in
  its `/usr/local/bin`. None of them was run.
- **Node.** 26.13.0 from the official tarball, checked against
  `SHASUMS256.txt`, first on the PATH for both identities.
- **Stable 0.1.812 HOMEs.** Two disposable roots, A and B. Each had its own
  HOME, `TMPDIR`, `XDG_RUNTIME_DIR`, `XDG_STATE_HOME`, `XDG_CACHE_HOME`,
  `XDG_CONFIG_HOME` and `XDG_DATA_HOME`. Every command ran under `env -i`.
  No harness CLI ran. Each HOME held:
  - the plugin tree of tag `squeal--v0.1.812` (`plugins/claude-code`) at
    `~/.claude/plugins/cache/hearsay/squeal/0.1.812`. `diff -rq` against
    this host's hub-installed 0.1.812 cache dir differed only in the hub's
    `.in_use` marker;
  - a user-scope `squeal@hearsay` entry in `installed_plugins.json`;
  - `bin/squeal-launcher` copied to `~/.local/bin/squeal` (format 10), and
    the line `launcher <path>` in `state/squeal/installed`, as stable
    `install.sh` `copy_launcher` writes them.

  Through that launcher `squeal --version` printed `0.1.812` in both
  HOMEs, and in B a stable daemon served a fixture before the upgrade.
  The installed stable CLI rejects `update --prerelease --check` with
  `usage: squeal update`, exit 2.
- **Transport and fixtures.** As in R4: a separate `sqrunner` user ran an
  unprivileged OpenSSH 9.6p1 sshd on `127.0.0.1:2222`. Logins used public
  keys only, with a pinned host key and `BatchMode`. The client side
  could not read the local home (mode 0750). Fixtures were synthetic
  Vitest 5.0.3 repositories with 9 and 62 readers of `src/core.ts` plus
  one cold test, and `baseline.onStart: lookup-only`. Pools: one `ssh`
  pool, `planning: remote`, `whenLost: not-run`.
- **Driver.** R4's `scenario.py`, changed in three ways. It uses the
  prepared installed HOME instead of a fresh one. Its first call is
  `update --prerelease --check`. It calls hooks through the commands in
  the installed declarations: the plugin's `hooks/hooks.json` for Claude
  Code and `~/.gemini/config/plugins/squeal/hooks.json` for Antigravity.
  Those run `<native>/hooks/claude-code post-tool-batch` and
  `<native>/hooks/antigravity pre-invocation`, not `squeal hook`
  directly. `HSQ_HANDOFF_FILE` was added after `squeal start`.

## Upgrade from stable

| Step | Result |
| --- | --- |
| A: `install.sh --prerelease --version 0.2.0-beta.6 --release-source <dir>`, no terminal, no `--yes` | exit 1, `squeal install: confirmation requires a terminal or --yes`. Tree snapshot: 0 paths changed |
| A: same with `--yes`, every harness on the PATH | exit 0, `Installed native Squeal 0.2.0-beta.6. Restart open harness sessions.` |
| A: `squeal --version`, `squeal update --prerelease --check` | `0.2.0-beta.6`; exit 0, `Current: native versions/0.2.0-beta.6 (<home>/.local/bin/squeal); target: 0.2.0-beta.6 (linux-x64)`, 0 daemons. No network read |
| B: same with `--yes`, only `claude` on the PATH, a stable daemon serving | exit 0 in 535 ms. It listed `TS daemon PID 11243: <fixture>` and stopped it. No Squeal process was left in that fixture |

What the A install wrote, from a full-tree snapshot before and after:

- **Changed:** `~/.local/bin/squeal` (now `# squeal-launcher format 11`,
  `exec '<data>/squeal/native/current/bin/squeal' "$@"`), the 0.1.812
  plugin's `bin/squeal` and `bin/squeal-launcher` (the same script), its
  `hooks/hooks.json` (native declarations through
  `<data>/squeal/native/hooks/claude-code`), and `state/squeal/installed`.
- **Added:** `<data>/squeal/native/{current -> versions/0.2.0-beta.6,
  versions/0.2.0-beta.6/, hooks/{claude-code,codex,antigravity},
  previous.json}`, `~/.codex/hooks.json`,
  `~/.gemini/config/plugins/squeal/{plugin.json,hooks.json}`,
  `~/.pi/agent/settings.json`, `<config>/opencode/opencode.json`, and
  `<data>/squeal/{pi,opencode}/0.2.0-beta.6/` with `opencode/current`.

Every harness whose CLI is on the PATH is wired, even with no Squeal
plugin installed for it. B, with only `claude`, wired only Claude Code.

## SSH, installed package

| | 9 readers | 62 readers |
| --- | --- | --- |
| `squeal start` | exit 0, 140 ms | exit 0, 141 ms |
| SessionStart, both installed wrappers | exit 0, 19 ms each | exit 0, 19 / 16 ms |
| Edit to stored cold failure, no wait or run | 2.27 s, revision 1 | 2.51 s, revision 1 |
| PostToolBatch / PreInvocation | `FAIL`, "ran as sqrunner@`<sandbox>`", 25 / 25 ms | same, 30 / 29 ms |
| Cold fix wait | exit 0, 357 ms | exit 0, 724 ms |
| Source wait after the break | exit 1, 1.68 s, 9 of 9 `current` `fail` | exit 1, 5.37 s, 62 of 62, all 63 files current |
| Store after the break | 9 `fail` at revision 3 | 62 `fail` at revision 3 |
| Hooks after the break | 9 FAIL and the cold `FAIL -> PASS` | 27 shown, then `Not shown: 36 more changed checks (35 FAIL: 35 tests; 1 PASS: 1 test)` |
| Source wait after the fix | exit 0, 1.62 s, 9 of 9 `current` `pass` | exit 0, 5.37 s, 62 of 62 |
| Hooks after the fix | "9 checks recovered (FAIL -> PASS)" | "62 checks recovered" |
| `squeal stop` | exit 0, 90 ms | exit 0, 105 ms |
| Peak runner processes, local / remote | 0 / 5 | 0 / 6 |
| New SSH logins | 11 | 17 |

`status` named the pool as R4 did: `pool boat-ssh: ssh sq-remote: awake;
… planning remote; environment remote-key (linux/x64, Node v26.13.0)`.
The remote cache was `~/.squeal-remote/squeal/0.2.0-beta.6`, so the
remote runner host carries the beta.6 stamp. The sampler's local matches
were only the driver and its shell, whose paths contain "squeal". After
each stop no Squeal or runner process of HOME A was left. The only
remaining one was B's stable daemon, which B's upgrade stopped later.

## Rollback

### `install.sh --rollback` (HOME A, no daemon running)

Without `--yes` nothing changed: 0 paths differed. Its message was lost in
a truncated output, and it was not rerun. With `--yes`: exit 0, 104 ms.
Compared with the installed state:

- **Restored, byte for byte and mode for mode, to the stable originals:**
  `~/.local/bin/squeal` (format 10, `cmp`-equal to the plugin's
  `bin/squeal-launcher`), and the 0.1.812 plugin's `bin/squeal`,
  `bin/squeal-launcher` and `hooks/hooks.json`.
- **Removed:** `native/current`, `native/hooks/*`, `native/previous.json`,
  `~/.codex/hooks.json`, the two Antigravity plugin files,
  `~/.pi/agent/settings.json`, `opencode.json`, the Pi and OpenCode
  `0.2.0-beta.6` trees and `opencode/current`.
- **Kept:** `native/versions/0.2.0-beta.6` (the whole bundle, 38 MB
  binary) and its `native {…}` line in `state/squeal/installed` (7,042
  bytes, with the `launcher` line). Empty directories the install created
  are also kept: `~/.codex`, `~/.gemini/config/plugins/squeal`,
  `~/.pi/agent`, `<config>/opencode`, and `<data>/squeal/{native/hooks,
  pi, opencode}`.

Against the stable snapshot taken before the upgrade, the only changed
file is `state/squeal/installed`. The rest of the difference is the kept
bundle, those empty directories, and the scenario's own files (pools,
sessions, remote machines).

After rollback the launcher printed `0.1.812`. A stable daemon started in
the 9-reader fixture, on the store beta.6 had written. Revisions continued
at 5 and 6. It caught a cold failure and its fix. It ran that test locally
as `user`, although `pools.json` still named the `ssh` pool. Whether
0.1.812 should use that pool was not examined.

### `squeal update --rollback` (HOME B, beta.6 daemon running)

| Step | Result |
| --- | --- |
| `--rollback --check` | exit 0. Lists `native clone daemon PID 20203` twice, once for `<fixture>/.git` and once for `<fixture>`; one process |
| `--rollback`, no terminal, no `--yes` | exit 1, `squeal update: declined; use --yes for non-interactive runs`. No installer file changed; only the running daemon's own run files moved |
| `--rollback --yes` | exit 0 in 143 ms, `Activated TypeScript`. The daemon stopped |

It restored, removed and kept the same set as `install.sh --rollback` for
a Claude-only install. Afterwards `squeal --version` printed `0.1.812`,
and a stable daemon in that fixture caught a failure and its fix.

### Reinstall over the kept bundle

In both HOMEs, `install.sh … --yes` over the kept tree and then a rollback
(`install.sh --rollback --yes` in A, `squeal update --rollback --yes` in
B) both exited 0. They left 0 differences outside run and cache files.

## `squeal ci` with the installed bundle

The coordinator asked for this during the run, after the Rust test
`ci::record::record_to_export` failed in CI at `record.rs:188`. The
fixture mirrors that test's node:test case:
`{"nodeTest":[{"name":"node","include":["*.test.mjs"]}]}`, one
`a.test.mjs` with one passing test, a `package.json` and one commit. It
ran the installed launcher, with no upload and no real repository:

```sh
squeal ci record --shard=1/1 --out ../parts -- sh -c 'exec node --test --test-reporter="$SQUEAL_NODE_TEST_REPORTER" --test-reporter-destination=stderr a.test.mjs'
squeal ci export --parts ../parts --out ../out.gz --with-input-hashes
```

| Case | record | `evidence` in the part | export |
| --- | --- | --- | --- |
| No `CI`, files under 2 s old | exit 0, `wrote 1 part with 1 test file` | `{}` | exit 0, `Exported 0 test files, 0 results`, `left out node:a.test.mjs: its shard recorded other content, or none, for a.test.mjs` |
| `CI=true`, files under 2 s old | same | `{}` | same as above |
| `CI=true SQUEAL_TEST_SETTLED_MS=-Infinity`, as the Rust test sets | exit 0, plus the warning `SQUEAL_TEST_SETTLED_MS=-Infinity is set, which is for Squeal's own tests …` | `a.test.mjs`, `package.json` | exit 0, `Exported 1 test file, 2 results, to …/out.gz.` |
| `CI=true`, files 90 s old | exit 0, `wrote 1 part with 1 test file` | `a.test.mjs`, `package.json` | exit 0, `Exported 1 test file, 2 results, to …/out.gz.` |

The part names `squealVersion` `0.2.0-beta.6` and `keyFormat` 21. Its
reporter is the bundle's own
`versions/0.2.0-beta.6/dist/ci/node-test-reporter.mjs`. So the installed
bundle meets that test's node:test assertions. The empty evidence for
fresh files is the settle guard, not a defect. The Vitest half of that
test and its TS oracle comparison were not run here.

## Findings

1. **Rollback keeps the bundle.** `versions/0.2.0-beta.6` stays, with its
   `native` record. That is the installer's design (`removeTree` skips a
   bundle on rollback), and a later reinstall reused it cleanly. A user who
   expects rollback to free 38 MB would be surprised. `--uninstall` was
   not tested.
2. **Empty directories stay** after rollback, for every harness the
   install wired.
3. **Every harness on the PATH is wired**, including ones with no Squeal
   plugin (Codex, Pi, OpenCode and agy here). Rollback removed each of
   those writes.
4. **No terminal means `--yes`.** Both the install and both rollbacks
   refuse without it and change no installer file. The R4 setup always
   passed it, so nothing else here depends on it.
5. **Duplicate daemon line.** `update --rollback --check` lists one
   process twice, once for the clone's `.git` and once for its worktree.
   This is cosmetic.
6. **Stable after rollback ran locally** with the `ssh` pool still
   configured. This was observed, not examined.

## Limits

- One sandbox, a loopback sshd, one repetition per scenario. Timings carry
  no network cost.
- The stable layout was built from the tag's plugin tree, not by
  `claude plugin install`. No marketplace, `known_marketplaces.json` or
  Codex runtime was present. A real hub install can carry more records
  (other scopes, Codex data) that this did not cover.
- Hook payloads were synthetic JSON, sent through the installed wrapper
  commands, not real harness sessions. Waiter and stop-slow commands were
  not run.
- No `command` provider, no managed guest, no connection loss, no
  `--uninstall`, and no Node 22.19.
- The no-`--yes` message of `install.sh --rollback` was not captured.

## Reproduce

The scripts stay outside the repository with the raw logs, which contain
sandbox paths and host names: `stable-home.sh <iso> <plugin-tar>`,
`snap.py`, `snapdiff.py`, `scenario-b6.py` (R4's `scenario.py` with the
changes above), `ci-case.sh`, and R4's `boat-setup.sh` and
`make-fixture.sh`. The plugin tar is `git archive squeal--v0.1.812
plugins/claude-code`. The parent coordinator collects them.

Sandbox cost: about 11 minutes on `default`.

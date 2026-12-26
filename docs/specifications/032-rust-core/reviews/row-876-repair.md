PASS d762d771ce66cd9df8ab95a0d071fdbce4f0f85a

# 032-876: update beside containers and processes hidden by a different group

`cf79cb64a5eebe37129f23766e48f96d72ddeb7d..d762d771ce66cd9df8ab95a0d071fdbce4f0f85a`. **No new blocker under §6d.** The remapped installation does break; the stopped-container control below is why it is a note, not a clean bill of health for that layout.

## Rules written before running

Do not switch while a writer uses this installation, repository or store, even across a container boundary or with another group. Never signal without proof of ownership and identity at stop time. A private installation on a private disk must not block. A refusal must say which PID, where and what to do, and keep the previous installation usable. Apply the same rules to rollback and the installer.

## Verification

- `GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD` matched; `git diff --check` over the range was clean. Isolated Linux x64 VM, Docker 29.7.0. Exported the pin without research and results; `git write-tree --prefix=rust/` = `19acbe2c3ab54d18c372ed59a605bbaa8b177fdd`, `src/` = `3b09c8b16d021f53ecdecce9bd50dfe56afd69ff`; both and the `install.sh` blob matched the pin.
- `pnpm install --frozen-lockfile`, `pnpm run lint` (5,591 files, 3 warnings, 2 infos), `pnpm run typecheck`, `pnpm run build`: exit 0. `git diff --exit-code` after build: 1 (five bundled CLIs and Codex runtime metadata, none touched by the range). Restored the pinned bundles before packaging.
- `cargo fmt --check` and `cargo build --locked --release -p squeal-cli` passed (Rust 1.100.1). `tsx scripts/package-rust-bundle.ts --target x86_64-unknown-linux-musl --version 0.2.0-beta.81 --binary <release CLI> --out <local source>` packaged the local Linux release build, not a cross-build. Binary SHA-256 `0086c28debc1ef0cba31f167836325814afeda4dc6370df08d9c026b1352b5b1`. Initial descriptor used the export commit; repacked with `--commit` at the pin for the launcher and delivery controls, identical binary, archive SHA-256 `7adf1e0c2a8fe039b849ba115f3d99e8f22af143854ef853197b83d1be1349d3`.
- `cargo test --locked --release -p squeal-cli --test cli --bin squeal -- update::loaded::containers update::container:: update::active:: update::loaded::tests --test-threads=1`: 22 unit and 10 integration passed, real Docker.
- `squeal checks` worked; repeated `squeal status --wait 60000 install.sh rust/crates/squeal-cli/src/update/container.rs test/cli/install-sh-containers.test.ts` timed out before revision 51 was listed. No affected verdict. `gh run list --commit <pin>` returned `[]`; no full suite or release benchmark claimed.
- `pnpm exec vitest run --maxWorkers=1 test/cli/install-sh-containers.test.ts test/cli/install-sh-loaded-writers.test.ts test/e2e/spec-027-docker.test.ts` with a local Node 26.13.0 image: **28 passed, 1 failed, 2 skipped on each Node**. `install-sh-containers.test.ts:65` timed out waiting for the store socket before installation: the other-group fixture on 26.13.0 and the managed-container fixture on 22.19.0 (the guard also caught its daemon and Docker client). Each passed on the other Node. Both scenarios worked independently below.

## Real switches

Used the `v0.1.812` TypeScript plugin, a registered launcher and separate disposable installations. The updater under test was the candidate `squeal update --yes --prerelease --version 0.2.0-beta.81` against the stated starting installation, then the selected CLI's `update --rollback --yes`. Also ran `sh install.sh --claude --yes --prerelease --version 0.2.0-beta.81` and `sh install.sh --rollback --yes`. Local release source; the pin's version is older than the published betas. Verified the selected launcher with `--version`, compared file hashes, modes and link targets, and checked PIDs with `docker top`. Busy means a real node:test edit had entered a wait in the test body.

| Setup, UID 1000 | Observed |
| --- | --- |
| Private disk, same spellings for project and plugin; GID 0 and 1000 | From stable and installed beta.137, candidate switched and rolled back to stable in all four cases. Installer from stable and its rollback also succeeded in both groups. Container daemon kept its PID. |
| Stable with host repository **or** plugin bound at the same path; both groups | Both updaters refused idle and busy, named PID and container and advised `squeal stop`; hashes and version unchanged, daemon alive. After stop inside, both switched. |
| Native with either bind, idle and busy | Candidate rollback refused with PID, container and remedy in both groups, unchanged; succeeded after stop. Installer agreed for hidden GID 0; visible GID 1000 is note 2. |
| `sg docker -c 'squeal start'` beside the updater, GID 988 | Kernel denied reading the process root, as for GID 0 above. Native updater stopped the stable daemon for update and the native daemon for rollback; installer refused each with PID, root, EACCES, stop and retry. Both retries succeeded after stop. |
| Stable owns its own Docker runner | Verified a current test result and a live runner. Both update paths stopped the daemon, removed the container and switched; both rolled back. |
| No Docker client or engine socket in the test environment | CLI update and rollback succeeded; installer and rollback also succeeded on a fresh fixture. |
| PID exits after listing | At the real installer's terminal confirmation, stopped the listed stable daemon, verified it gone, then answered yes. Switch succeeded; no signal to the departed PID. PID reuse not forced. |

`strace -f -e trace=kill,tgkill,pidfd_send_signal` recorded no candidate signal to a container process. The candidate installer's SIGTERM was to its own host daemon in the managed-runner case. Two beta.136 installer controls did signal container daemons and timed out. No test containers or daemons remained; VM deleted.

## Notes and controls

1. **032-949, proven** (`update/container.rs:140`, `install.sh:1258`): a shared plugin at a different path looks private; compare the program's device and inode through the process root with the managed entry files, refuse and name the container on a match, and give the launcher a local Node fallback or actionable error.
2. **Proven, also beta.136** (`install.sh:1372`): a visible detached native writer with no HOME, a private runtime and executable under `native/current` survived installer rollback with either bind; count a shared writer before filtering by the host's runtime and versions directory.
3. **Proven, also beta.136** (`update/active.rs:321`): with the repository mounted as `/project` and a private plugin, update refused `cannot find clone for /project` without PID or remedy; report the container before resolving its path on the host.
4. **Proven, also beta.136** (`install.sh:1941`): after a CLI switch and rollback, installing that same version with the shell script refused `unowned directory`; stable still worked.
5. **Bootstrap**: invoking the shipped beta.137 updater itself beside the private stable refused in both groups; installing the new package does not change the updater already executing.

### Why note 1 is not a new blocker

Bound just the host plugin read-only at `/opt/sq`, private `/project` and store, GID 1000. Confirmed the same `dist/cli/squeal.mjs` device and inode. Repeated with the whole Claude configuration tree bound under a different user's home. In both layouts the candidate switched during a test. With the plugin bind, beta.136 instead refused `cannot find clone for /project`. **Deciding control:** stopped stable, stopped Docker's container, updated the host with published beta.136 to beta.136 and restarted that same container. In both layouts `bin/squeal --version`, `start` and the SessionStart hook exited 127, just as on the candidate: they tried to execute an absent absolute host path.

On the candidate the in-flight test finished and its current pass persisted. Direct Node entry points for the CLI, SessionStart and PostToolBatch still reported FAIL then PASS live and after two daemon restarts. Only `bin/squeal`, `bin/squeal-launcher` and `hooks/run` changed; nothing was removed. A second switch to beta.137 changed no further plugin files. Its own updater refused rollback with the private project active; candidate rollback restored all three files. Normal hooks then reported FAIL and PASS again, and the host started, passed and stopped.

FAIL 603f7c112edebe4889afba3533a7439b7a6947ba

Three proven blockers (R4-B8, R4-B12, R4-B10), no new should-fix items or nits. Rows 032-346 and 032-347. The exact R3 reproductions pass, including the independent store PID check. The new recognition rules also accept unrelated launchers and processes, misclassify a spaced native command on Darwin and lose an uncommented registration.

## Verification

Narrow review against `wave-11c-r3.md`, `tasks/wave-11c.md` and D3/D15. `export GIT_NO_REPLACE_OBJECTS=1 CARGO_PROFILE_DEV_DEBUG=0 RUST_TEST_THREADS=3`. Linux x64, temporary HOME, XDG data/config/state/cache/runtime and temp directories. No live installs, local full suite or benchmark.

```text
git rev-parse HEAD HEAD^{tree}
603f7c112edebe4889afba3533a7439b7a6947ba
b36c0c9a08ef2da22c9f4bd810a13e42140db69c
git diff --shortstat 4d19cf3eb8..HEAD     9 files changed, 377 insertions(+), 58 deletions(-)
git diff --check 4d19cf3eb8..HEAD         empty
git status --short                         empty before and after build and probes
pnpm install --frozen-lockfile --store-dir=<pnpm store>    Done in 1.8s (12.15.0)
pnpm run build                              exit 0 (Node 26)
```

On **both v26.13.0 and v22.19.0**, `node -v` and `pnpm exec node -v` agreed. Selected Node first on PATH and in `SQUEAL_NODE`, other in `SQUEAL_PEER_NODE`. Own build in `rust/`, Cargo 1.100.1. Task-required Vitest runs via `SQUEAL_BIN=$PWD/rust/target/debug/squeal squeal hold -- pnpm exec vitest run` with these arguments:

```text
sh -n install.sh; cargo fmt --check                                    both 0
cargo build --locked -j 2 -p squeal-cli                                Finished dev
cargo clippy --locked -j 2 -p squeal-cli --all-targets -- -D warnings    exit 0
cargo test --locked -j 2 -p squeal-cli --bin squeal -- update::         6 passed, 52 filtered
cargo test --locked -j 2 -p squeal-cli --test cli -- update:: remote::pools::help:: status_at::usage_and_clean_head
                                                                        35 passed, 226 filtered
test/cli/install-sh-rust.test.ts test/cli/update-cutover.test.ts test/cli/install-antigravity.test.ts
                                                                        29 passed, 3 files
test/contracts/cli/cli.parity.test.ts -t cli/help                       1 passed, 297 skipped
pnpm run lint                                                           5528 files, 3 warnings, 2 infos, exit 0
pnpm run typecheck                                                      exit 0
pnpm run check:private                                                  6357 added lines in 43 files, ok (local denylist empty, skipped)
pnpm run check:version origin/main                                      0.1.812 -> 0.1.812, adapter 1.0.4 -> 1.0.4, ok
```

`squeal checks` listed 2905 files. `squeal status --wait 60000` with the nine delta paths at revision 8: 15 selected files current, no known failures. No combined verdict (six Rust paths unmatched). One unknown worktree-wide.

`gh run view <id> --json databaseId,name,attempt,headBranch,headSha,status,conclusion,jobs` on `cand/032w11c-r4` at the exact SHA above:

| Workflow | Run | Result |
| --- | --- | --- |
| Private material | 50556542301 | Attempt 1 success |
| Rust release bundles | 50556542223 | Attempt 1 success, Linux and Darwin x64/arm64 |
| Rust parity | 50556542347 | Attempt 1 success, all 6 jobs |
| Rust | 50556542300 | Attempt 1 success, Ubuntu x64/arm64 and macOS 26 |
| CI | 50556542209 | Attempt 1 success, six Node 22 shards, Node 24, Node 26, CI result, export and publish |

Step 6c **unverified**. No pair or pending benchmark owner recorded on these rows for `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe` vs `603f7c112e` (daemon/store and hook paths). No benchmark requested here.

## Proven blockers

Independent fixture: fresh isolated home per switch, `s=$HOME/.local/bin/squeal`, `p=$r/plugins/claude-code`, `r` the checkout, `native=$r/rust/target/debug/squeal`. Export `SQUEAL_NATIVE_HOME=$HOME/native`, `SQUEAL_RELEASE_SOURCE=$asset`, `XDG_DATA_HOME=$HOME/data`, `XDG_CONFIG_HOME=$HOME/config`, `XDG_RUNTIME_DIR=$HOME/run`. Create bin and runtime dirs. From the candidate root:

```sh
strip -o "$tmp/squeal" "$native"
node --import tsx scripts/package-rust-bundle.ts --target x86_64-unknown-linux-musl \
  --binary "$tmp/squeal" --out "$asset" --version 0.1.812
```

For live TS cases, use the R3 git fixture with `node_modules/`, committed `nodeTest` config and `a.test.mjs` in `$HOME/work tree`. Start via `node "$HOME/squeal/bin/squeal" start` with that alias linked to `$p/dist/cli/squeal.mjs`. Wait for a `squeal-code-*.sock` socket, then read both PID rows with `ps -ww -U "$(id -u)" -o pid=,args=` and verify nonempty `/proc/<pid>/cmdline`.

### R4-B8. A shared preamble or partial wrapper authorizes replacement and writer shutdown

`rust/crates/squeal-cli/src/update/install/history.rs:40-45,70-89`, `install.rs:142-146,199-206`. A link needs only the shared three-line preamble and a canonical basename. A regular file needs just one extra function declaration. The wrapper test does not even require the last `exec`. Rust accepted each of these independently on both Nodes:

```sh
# 1. Link to a 146-byte truncation. For 2, replace head with cp of ps.mjs to the same target.
mkdir -p "$HOME/myapp/bin"
t=$HOME/myapp/bin/squeal.mjs
head -n3 "$p/dist/cli/squeal.mjs" > "$t"; chmod 755 "$t"; ln -s "$t" "$s"
# 3. Regular truncated wrapper (574 bytes), in a fresh home.
head -n11 "$p/bin/squeal" > "$s"; chmod 755 "$s"
# 4. Regular unrelated script (221 bytes), in a fresh home.
head -n3 "$p/dist/cli/squeal.mjs" > "$s"
printf '%s\n' 'function squealVersion() {' ' return "mine";' '}' 'console.log(squealVersion());' >> "$s"
chmod 755 "$s"
```

With writers running, `"$native" update --check --version 0.1.812` said `Current: TypeScript`. `"$native" update --yes --version 0.1.812` exited 0, `Activated 0.1.812`. Both PIDs gone and launcher replaced in all eight switches. Case 1 daemon/store: 1478151/1478225 on 26, 1534550/1534700 on 22. Expected unrecognized, refusal and both writers untouched.

Use the same bounded CLI-specific content check for links and files. Check the complete small shipped wrapper. For example, compare known shipped bundle size and prefix against build-time constants, not filename or one line. Keep `--check` bounded and never execute the old target. Test all four refusals with live writers.

### R4-B12. Ambiguous argv gives false TS writers and misses a native daemon

`rust/crates/squeal-cli/src/update/active.rs:47-61,117-118,137-171`. The new suffix accepts **any** `dist/cli/index.js`. An ordinary Node comm bypasses `writer()`. On Linux Node 26, with an empty git repo and no Squeal daemon, run `node "$HOME/myapp/dist/cli/index.js" daemon "$HOME/repo"` where the file contains only `setInterval(()=>{},1000);`. No Squeal lock or socket. The same check as above reported `TS daemon PID 1554913`. `--yes` exited 1 with `PID 1554913: No such file or directory (os error 2)`. The process was not signalled. With the non-git `myapp/dist/cli` directory as argument, even `--check` failed `cannot find clone`. This blocks an otherwise clean switch and misstates ownership.

Darwin classifier proof, not a macOS end-to-end run: `rust/crates/squeal-ps/src/darwin.rs:124-135,221-223` splits `ps` command text on spaces. Compiled the candidate's `command` and `is_script` with `rustc --edition 2024` and that split:

```text
["/tmp/My", "App/squeal", "daemon", "/tmp/repo"] => Some((Ts, "/tmp/repo"))
["node", "/tmp/My", "App/squeal", "daemon", "/tmp/repo"] => Some((Ts, "/tmp/repo"))
```

The first command is native. R4 now takes the TS branch instead of identifying it as native. With comm `My`, no Darwin fd listing and only the native socket (`runtime/squeal/`, not the TS endpoint), discovery skips it. The prior classifier also missed it. No claim of a live Darwin switch.

Resolve ambiguous argv using executable or PID-bound endpoint identity. Require writer evidence before reporting generic Node matches or looking up their clone. Preserve namespace and pre-stop identity checks. Test both split argv shapes, real spaced executable paths and an unrelated Node CLI without locks. Do not lose the real checkout alias.

### R4-B10. Removing comments also removes a real registration following a URL

`install.sh:1296-1304,1319,1326-1328`. Vary only the single-quoted value in the new unquoted-keys control. In a fresh `$XDG_CONFIG_HOME/opencode/opencode.jsonc`, put this on one line, substituting the real absolute data path:

```text
{ url: 'https://example.org', plugin: ["file:<XDG_DATA_HOME>/squeal/opencode/current"] }
```

`sh "$r/install.sh" --native --version 0.1.812 --yes --opencode` exited 0 on both Nodes. JSONC bytes unchanged, **and** a new `opencode.json` with the same plugin string. The guard protects only double-quoted strings. `//` consumes the rest of the line and R4 consults that stripped text instead of the original. This is a duplicate written to disk, not a claim that OpenCode parses malformed JSONC. Protect quoted spans including single quotes and escapes in the malformed fallback. Keep ignoring real comments. Add the URL case next to the unquoted control.

## What fits

- **R3-B12 original cases closed on Linux.** Per Node and tool, independently switched five live pairs: the `bin/squeal` alias, `$HOME/squeal/dist` linked to the built `dist` with `cli/index.js`, `squeal.mjs`, copied interpreter named `node22` and that interpreter with `dist` renamed `dist.old` after startup. Used the shipped `squeal-launcher` at `s`. Rust `update --yes --version 0.1.812` and shell `--native --version 0.1.812 --yes --codex` reported both PIDs, left neither alive and no nonempty SQLite WAL in 20/20 switches. Native `"$HOME/My App/squeal" daemon "$HOME/work tree"` was identified as native and stopped by both tools on both Nodes. Shell still checks namespace, argv, lock and identity before signalling. Rust still pins the stop endpoint.
- **R3 note 1 closed.** `test/cli/update-cutover.test.ts:158-192,260-282` waits for the code socket name and obtains the store PID from `ps` before comparing the census, not from the installer's own output.
- **R3-B10 original cases closed.** Comment-only and comment plus `{ broken` created exactly `{plugin:[entry]}`. Incomplete literal, unquoted keys with `'dark'`, active tuple and valid commented escaped string created no primary. All preserved JSONC bytes on both Nodes.
- **R3-B8 original cases closed.** With `.local/dist` pointing to shipped `dist`, relative `../../plugin/bin/squeal`, absolute shipped wrapper and direct 6,437,717-byte CLI links all reported TypeScript, switched and restored exact `readlink` and working `--version`. Regular CLI copy also restored byte-for-byte. The first Node 22 direct probe mistook a trailing SQLite warning on combined output for a version mismatch. Checking the version line passed. Ordinary `myapp/bin/squeal` printing `mine` and `ps.mjs` as copy and link all reported unrecognized, refused `--yes` and kept both writers. `--check` returned unrecognized for an 8 GiB sparse regular file. `read_with` limits status reads to 16 KiB, while switch snapshots still read the entire file.
- **Frozen surfaces.** No R4 changes to SQLite v1 schemas, key inputs or `KEY_FORMAT_VERSION = 21`, protocol, `rust/shims/`, plugin bundles, package or inventory. `inventory.txt` has 47 entries. Package and stable `SQUEAL_VERSION` remain `0.1.812`.

## Should-fix, nits and next wave

No new notes or nits. R3 notes 2 and 3 were not reopened. Keep verification and ownership before drain, worktree before store, Rust's 60 s stop budget and shell's 15 s per group. Do not land this SHA. Apply the repair budget in `docs/process.md` step 6 before proceeding. Require a new independent review and exact-SHA CI.

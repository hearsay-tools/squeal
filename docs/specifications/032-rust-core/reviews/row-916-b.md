PASS 5993e8b4387daf25176a14f0eb9e8d1867a06785

## 032-916: recheck of the unconfirmed refresh

Zero blockers. The old pass after a break and the old failure after a fix are no longer presented as current when the daemon cannot finish its scan. No regression in the small projects or in hook delivery.

### Build and tests

Compared `8b2ebc504b` to its single child on Linux x64, Node 24.22.1. `GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD HEAD^{tree}` confirmed the candidate and tree `23cc529ebc148bad7395614e822269fb0c532cd0`. `pnpm install --frozen-lockfile`, `pnpm run lint`, `pnpm run typecheck` and `pnpm run build` succeeded. The build regenerated the same 11 plugin files as before. Restored them before `cargo fmt --check` and `cargo build --locked --release -p squeal-cli`, which passed on both clean trees. SHA-256 of each running daemon's `/proc/<pid>/exe` matched its release binary:

- Parent: `9ad554d026f6c912e1af591d408b2cfa3a31b79873f4d3c5bb8ec8e9b2d6895e`.
- Candidate: `243b64fd54d3857854a4e05873ab1c862950933d854a9ba2daa7393d04a958e3`.

`cargo test --release --locked -p squeal-cli --test cli daemon::no_watcher:: -- --test-threads=1`: 5 passed, 0 failed, 620 filtered, including the forced Git error. `gh run list --commit 5993e8b4387daf25176a14f0eb9e8d1867a06785` returned `[]`. For this review file, `squeal checks` listed no test files and `squeal status --wait 60000` twice exited 3: the remote stayed dormant, so the selection is unknown.

### Reproduction from row-916.md

Filled the remaining 104 of 128 inotify instances until EMFILE, separately 65,470 or 65,472 of 65,536 watches until ENOSPC. No limit changes. In a fresh committed project for each trial, settled `unique916` passing with imported value 0 or failing with 92. Renamed a prepared folder of 400 subfolders with 1,000 empty `.txt` files each into the project, changed the import to 93 or 0 and immediately ran one command. Read stdout alone. All 216 daemon checks across the 72 trials found zero watches. `node --test edit.test.mjs` and the subsequent `status --wait 30000 edit.test.mjs` agreed on 36 failures and 36 passes.

- `start` took 2,021 to 2,028 ms and kept exit 0. After the daemon greeting, stdout said `No verdict:` and counted one unknown file. The earlier failure appeared as unknown, outside the count.
- `why unique916 --json` took 2,006 to 2,007 ms, exited 3 and returned `result: none`, `reason: unsynced`, `knownState.validity: unknown` in both directions under both limits. Text said `No verdict:` and marked the prior outcome unknown.
- `status`, `status edit.test.mjs`, `failures`, `code`, `setup --check`, `lint` with Oxlint, each in text and JSON, and `checks` in text withheld the verdict. JSON gave `none` and `unsynced` (under `selection` for named status). Exit 3 except `setup --check`, which kept 0. `status --at HEAD` in text and JSON reported one unknown and zero unchanged, exit 3.

### Ordinary use

With working watches, EMFILE and ENOSPC, compared the same 18 command forms plus `status --wait 5000` and `status --wait 5000 edit.test.mjs --json` on both builds after settling each break and fix. All 120 pairs agreed on verdict and exit, with no needless unsynced result. Also edited immediately before `start`, both forms of `why` and both forms of plain `status` under both limits. A successful scan marked old results stale or pending, never current.

In each mode on each build, registered a Claude Code session. After settling a break and fix, called PostToolBatch first, then repeated with Stop first for another break and fix. Each delivered `PASS -> FAIL` and `FAIL -> PASS` once. Follow-up calls were silent. The longest candidate Stop took 41.61 ms.

Not tested: full suites, formal benchmark, other platforms, setup writes, live harness UIs, disconnect injection or unannounced edits during an ongoing wait.

# Wave 5 R5 B1: patch risk and TypeScript precedent

**Recommendation:** Treat this as a narrow, pre-existing risk of reporting a stale pass as current, not a Rust-only regression. Matching TypeScript here would still report a passing test at a key that fails.

| Question | Answer | Evidence |
| --- | --- | --- |
| How likely is this exact sequence? | Unlikely in ordinary patch editing or installation. It takes both a special file layout and a timed change and reversal. No incidence estimate. | Inferred from [R5 B1](../reviews/wave-5-r5.md) at `c9194a9b37` and the 0.1.809 paths below. |
| Did TypeScript have it? | Yes. It accepted the original run, not a retry or a cached pass. | Verified by experiment, 0.1.809, Linux x64, Node 26.13.0, 2026-12-13. |

## What the real daemon accepted

**Verified by experiment, 0.1.809.** At `2d8a1633a4`, `git diff --exit-code <ref> HEAD -- src package.json plugins/claude-code` returned 0 with no output for both `72d00fb392` and release `squeal--v0.1.809^{commit}` (`09bff0d1a1`). Used the committed `plugins/claude-code/dist/cli/squeal.mjs` as `$cli`, not a rebuild. `node "$cli" --version` printed `0.1.809`. Each arm had its own scratch Git repo, empty store, HOME, XDG directories and temp directory. `node "$cli" daemon "$repo"` ran in the foreground. Inspected `.git/squeal/store.sqlite` read-only during the run and after shutdown.

1. Followed [the fixture](../../../../rust/crates/squeal-engine/tests/assembly/reverted_inputs.rs) with R5's **initially absent** `peer`. npm `node_modules/.package-lock.json` contained `{"lockfileVersion":3,"packages":{}}`. Git tracked `patches/linked -> ../other`; `other/*` was ignored (`git check-ignore other/flag.patch`), with `n` in `flag.patch`. One `nodeTest` project `app`, `**/*.test.mjs`, baseline `lookup-then-run-missing`, `observe.runtimeInputs`, coverage and complexity off, no declared inputs. `a.test.mjs` logs its PID, waits for `go`, reads `patches/linked/flag.patch` once, logs the byte, waits for `done`, throws `no flag` unless it read `y`. Gates in `../tmp/`, not a TS command hold. An initial setup attempt timed out waiting for `started` via `TMPDIR`; it never reached the edits.
2. After `started`, rename `other/new` (`n`) over the patch (inode `1805329711` to `1805336967`), then hard-link the replacement to `peer`. Wait for each committed `revisions` row before proceeding. All three triggers were `watch`, sole path `peer`. At each step `file_hashes` matched the patch inode and `git hash-object peer`.

| Revision | Change (blob prefixes) | Next action |
| --- | --- | --- |
| 1 | absent to `ef073cc45ccc` (`n`) | Write `y` in place through `peer`. |
| 2 | `ef073cc45ccc` to `e25f1814e515` (`y`) | Release `go`. Wait for `seen y`, then write `n` through `peer`. |
| 3 | `e25f1814e515` to `ef073cc45ccc` (`n`) | Release `done`. The same PID finished with `y`. |

The full key at selection, each wait, completion and in the control was `a660abc326859309a7ec87f23ce29d4f048b01a4076779e55e9e63997e9e5011`.

- **Flight:** `test_file_keys` stayed at revision 0, `running`, with no results through the third wait. Exactly one `runs` row (`57aceb95…`, revision 0, `completed`). Both `results` rows reference that run at revision 0. Both `known_states` (test and file load) were `pass/current/own`. Final `test_file_keys`: revision 3, pending NULL. `node "$cli" status --wait 4000`: `Known failures: 0; all 1 test file current`, `0 running, 0 queued`. No cancellation, second execution or cache hit.
- **Fresh `n`:** Same final layout before startup, both gates open. Two completed revision-0 runs (`e625e1f8…`, `cd3d7fa4…`) both read `n`. `first-seen-fail` transition, `reruns:` metadata at this key with `pending:false`. The second run owns the final test `fail/current/own` (`no flag`), file load pass. This is the automatic new-failure rerun (`src/core/scheduler/rerun.ts:86-112,134-139`), not a retry of the flight.
- **Key cross-check:** Both environment descriptors' `installedDependencies` matched `SHA256(JSON.stringify(["squeal-installed-scoped/1",[],patchDigest]))` with `patchDigest` the hex SHA256 of NUL, `linked/flag.patch`, NUL, `1`, NUL, `n`: `88c27bee7418…` for the outer hash versus `74d5a3b349d2…` without patch entries. The linked patch really contributed. The stored closure was just `a.test.mjs`; runner environment files were empty.

## Why the guards missed it

**Read in source code, [0.1.809](https://github.com/hearsay-tools/squeal/tree/09bff0d1a10322be8c16fcab11e63520c4c06246/src/core)**. Paths relative to `src/core/`.

- **Key:** `keys/environment.ts:63-71,151-181` and `keys/files.ts:9-12,34-37` hash relative patch names, lengths and bytes, not inode identity. `keys/dependencies.ts:51-69`, `scheduler/keying.ts:435-475` and `keys/check-key.ts:57-77` carry that digest through the environment into the file key.
- **Invalidation:** `scheduler/batch.ts:80-94` records the changed names and structural listings for active runs. `scheduler/revision.ts:147-158` provisionally rekeys environment readers. `scheduler/keying.ts:592-600,1478-1483` and `scheduler/lockfiles.ts:101-128` match runner files, lockfile paths and logical patch prefixes, not hard-link identities. `peer` matches none. Seeing both edits did not make them patch edits to TS.
- **Stability:** `scheduler/tier-live.ts:63`, `scheduler/keying.ts:1468-1475` and `scheduler/tiers.ts:260-277` snapshot closure, runner environment files and lockfile, not every patch hashed above. Supersession checks input names (`scheduler/decide-yields.ts:217-225,260-269`). Disk and touch checks cover selected inputs and observed growth (`run-evidence/run-evidence.ts:100-108,150-157,319-334`, `scheduler/stability.ts:141-151`). Neither alias entered this test's stability inputs. The separate install check compares non-dot `node_modules` entries and manifest/lockfile stats, not patches (`scheduler/install-stamp.ts:89-118`, `scheduler/record.ts:244-252`).
- **Observation:** `types/policy.ts:585-588` defaults runtime observation on and startup to lookup only. The probe overrides both. The node:test adapter still reports module loads, distinct from the optional `observeIgnored` read recorder (`src/runners/node-test/adapter-environment.ts:110-113`, `src/runners/node-test/run/run.ts:132,240-247`).
- **Acceptance:** `scheduler/store-decision.ts:74-75,155-193` tests instability against inputs plus growth. With no intersection, superseding run, withhold or growth, equal keys suffice, not equal revision numbers. `scheduler/record-tier.ts:110-116,212-220,272-301` stores with the original provenance and applies the result as current.

## Practical exposure and limits

**Inferred, 0.1.809 and R5.** The exact R5 case needs a keyed patch behind a symlink into ignored storage, replacement after selection, a visible hard link to the new inode, two separately observed in-place writes, and a check sensitive to the temporary value before restoration. An independent copy shares no inode. Renaming a new file over `peer` breaks the link instead of writing through it. A normal tracked `patches/...` change has a matching logical prefix. An install that moves the stamp requeues the run. A test using already installed code need not see any change when only the patch text changes. Package links alone do not establish this sequence; the pnpm lockfile entry itself has `patches: null`. Those distinctions do **not** prove all tracked edit/revert races safe: patch membership alone does not put a file in TS's stability snapshot.

This was a gated direct file read, not a package manager applying a patch. The daemon warned about undeclared reads. No claim that replacement is necessary in TS, that the two implementations fail for identical reasons, or that enabling observation alone protects this read. No measurement of real-world layouts or timing, other hosts, other write spellings or ordinary installs. No Rust rerun.

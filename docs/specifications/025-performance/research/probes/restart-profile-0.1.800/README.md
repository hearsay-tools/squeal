# restart-profile-0.1.800 probes (throwaway)

Scripts and raw tables for `../../restart-profile-0.1.800.md`. Throwaway: run them only on a boat.dev sandbox, never on a development host. Each restart starts a real daemon, and `fullrun.sh` runs the whole suite. Sandbox layout: `~/in/*.tgz` (the project and each release's instrumented source), `~/ship` (these files), `~/proj` (the project), `~/b793`, `~/b800` (builds), `~/rp` (results).

Copied from `../restart-profile-wave18/`, with the builds renamed: `b793` is `squeal--v0.1.793`, `b800` is `squeal--v0.1.800`, and the store is filled by 0.1.793.

| File | What it is |
|---|---|
| `instrument.py` | Start marks, from `../restart-profile-wave18/`. An anchor may now be a list of alternatives, so one script fits both releases (0.1.800 passes `writes` to `readEnvironments` and `resolveClosures` and moved `recordOmittedTestFiles` in `dormantLookup`). On 0.1.800 only, it adds marks around the start reconciliation (`keys.reconcile-*`: paths, changes, touched paths), the listing table's check (`listings.*`: records loaded, directories read, moved, rows written), the touch deletion (`listings.forget-*`), the late walk of touched lists (`baseline.runtime-reconciled`, `baseline.touched-again`) and `unkeyTouched` (`dormant.reconciled`, `dormant.unkeyed`). `baseline.commit-first` and `dormant.settled` now name the miss files. |
| `instrument-sw.py` | Lock, feed and statement traces, unchanged from `../restart-profile-wave18/`. |
| `instrument-track.py` | Applied to both builds after `sequence.sh`, before `ab.sh`: splits `resolveClosures` and `trackUntracked` / `track` (paths offered, hashing, `checkIgnored`, rekey). |
| `setup.sh` | Node 26.13.0, the project (Squeal at `6dcc3038ae`) as a one-commit repo, each build's typecheck (`tsc --noEmit`; both show only the one existing test-file error, `raw/setup.txt`) and Claude Code bundle, the CPU and two `dd oflag=dsync` checks. |
| `fullrun.sh` | Fills the store with 0.1.793: `squeal start`, `squeal run --all --wait`. |
| `sequence.sh` | Full run, then 0.1.793 and 0.1.800: paths (a), (b0), (b1), 8 restarts and 1 snapshot restart each; store diffs; phase tables; `w800.mjs`; `lock.mjs`. |
| `ab.sh` | Interleaved control after `sequence.sh`: per path, 6 pairs of one 0.1.793 and one 0.1.800 restart (order swapped on even pairs), each from the store snapshot its own series left (`<path>-<build>-snap/snap-after-1`). Pair 1 is a warm-up after the rebuild and stays out of the medians. |
| `ignore-probe.sh`, `ignore-probe.ts` | The paths `trackUntracked` hands to `checkIgnored` at every start (closure paths in the steady store that git does not track), timed with `git check-ignore --stdin`, with `--no-index`, and through 0.1.800's `checkIgnored` and its symlink probe alone. |
| `restart.sh`, `diff-store.sh`, `marks.mjs`, `lock.mjs`, `verified-machine.ts`, `pools.json` | As in `../restart-profile-wave18/`. |
| `w800.mjs` | `../restart-profile-wave18/w18.mjs` plus the 0.1.800 fields (start reconciliation, listing check, touch deletion, walk reasons, miss files); medians over runs 2..n and 3..n. |
| `raw/restarts.txt` | Spawn to `serving` of every `sequence.sh` restart, in order. |
| `raw/ab-restarts.txt` | Spawn to `serving` of every `ab.sh` restart, in order. |
| `raw/w800.txt`, `raw/ab-w800.txt` | `w800.mjs` over the six sequence series and the six interleaved series. |
| `raw/<path>-<build>-marks.txt`, `raw/ab-<path>-<build>-marks.txt` | `marks.mjs --skip-first` phase tables. |
| `raw/<path>-<build>-storediff.txt` | Rows per table that differ across one steady restart. |
| `raw/lock-timeline.txt` | `lock.mjs` over the two (b1) sequence series. |
| `raw/ignore-probe.txt` | `ignore-probe.sh`'s output. |
| `raw/fullrun.txt`, `raw/setup.txt` | The fill's exit and length; the machine checks. |

Daemon logs are a task artifact (linked from the findings). Sandbox paths in the raw tables are written `~`.

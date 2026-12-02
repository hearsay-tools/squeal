# Probes for `../../daemon-busy.md` (throwaway)

Throwaway scripts, kept as the record of how the numbers in `../../daemon-busy.md` were made. `host-sample-1.txt` and `host-sample-2.txt` are the brief's two host profiles, unchanged.

## On the development host (read-only)

- `host-lives.mjs <squeal dir> <days>`: reads this repository's daemon logs and the store's `runs` table through a read-only connection; one line per daemon life, worktree ids replaced by `wt<n>`. `host-lives-summary.mjs <lives.jsonl>`: the per-day counts, spreads and the long-write sums of section 1. The output file is not kept (it is per-worktree host data).

## On boat.dev sandboxes only

Everything below ran only on sandboxes (`/home/user` is the sandbox's home), never on a development host: the scripts start and stop daemons, create worktrees and commit in the probe's repository copy. The repository is `git archive` of `squeal--v0.1.733` as one commit with its committed `plugins/claude-code` bundle.

- `setup.sh` (from `../watcher-cpu/`), `boot.sh`, `remote-boot.sh`: Node 26.13.0, the repository, `pnpm install`, the bundle copy; the patched bundle; the seed; then `chain.sh` with the scenario steps. `remote-boot.sh` first writes the fake `ssh` remote (`fake-ssh.sh`, from 020's `coverage-remote-cost` probes: spec 029 D2.5's fake, a second login directory on the same sandbox, no credential).
- `denv.sh`: the probe's XDG dirs; `start_daemon <root> <variant> <log> [port]` starts `squeal-<variant>.mjs daemon <root>` as `ensure` does, with `--inspect-port` so `prof.mjs` can attach to several daemons; `install` installs a worktree's dependencies offline from the store `setup.sh` filled; `mark` writes a phase boundary with `/proc` main-thread and process ticks; `quiet` waits for a quiet main thread and no run in flight.
- `seed.sh`: the main checkout's daemon runs `squeal run --all --wait` once, so later worktrees find every result stored.
- `life.sh <id> <variant> <port> [spread]`: one worker's daemon life (section 2 of the findings); `SHORT=1` the option lives (edits answered, no catch-up, no commit); `spread` 1800 the long-lived life. `multi.sh <id>`: three worktrees, one wide change, the same edit 5 s later in a second and after quiet in the third. `chain.sh` runs steps in order (`life`, `short`, `semi` with `--max-semi-space-size=64`, `multi`, `build`); `after-seed.sh` waits for the seed; `reset.sh` ended the first attempt (below) and restarted the chains.
- `patch.mjs <bundle> <variant>...`: writes `squeal-<variant>.mjs` next to the 0.1.733 bundle. `instr` adds a `DBUSY` line per `applyRunnerPart`, `storeClosures` and tier record (section wall times, counts, running totals of `encodeImports` and `setClosure`). Options on top of it, joined with `+`: `exists` (no encoding or `INSERT` when the key's walk is stored), `reuse` (the last bytes when the walk's JSON is unchanged), `pre` (deflate on libuv's pool before the lock).
- `prof.mjs`, `analyze-prof.mjs` (from `../watcher-cpu/`; the analyzer gained `--from`/`--to`, a time window in ms after the profile's start). `running.mjs` (from `../watcher-cpu/`): in-flight runs, read-only.
- `phases.mjs <phases.jsonl> <daemon log> [<profile> <prof.log> <bundle>] [--json]`: one life's numbers per phase; `collect.sh` runs it for every finished life on a sandbox; `summary.mjs` and `table.mjs`: spreads over lives and one line per life.
- `fanout.mjs <store> <path>...`: how many stored closures name each path (picks the edit targets).
- `bench-encode.mjs <store> [N] [R]`: per-walk cost of today's encoding, `JSON.stringify` alone, the `exists` check and an asynchronous deflate, on real stored walks.

## `out/`

One directory per sandbox (`a`, `l1`, `l2`, `l3`, `m`, `r`, `o1`, `o2`, `o3`), one per life inside, each with `phases.jsonl` (the boundaries) and `phases.json` (`phases.mjs --json`, the profile split per phase); `seed-phases.jsonl` per sandbox; `l1/bench-encode.jsonl`. Raw profiles, daemon logs and stores are not kept.

## The first attempt

The first lives of A, l1 to l3, m, r and o1, o3 had no dependencies: `pnpm install --offline` under the probe's `XDG_CACHE_HOME` did not find the store `setup.sh` filled, so the daemons never listed a test file, and `prof.mjs` connected to the wrong port (`SIGUSR1` opens the inspector on 9229 unless `--inspect-port` is given). `reset.sh` removed those worktrees and outputs and started the chains again; no number in the findings comes from that attempt.

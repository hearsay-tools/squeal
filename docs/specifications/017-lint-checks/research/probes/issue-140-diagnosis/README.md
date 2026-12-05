# Probes for `research/issue-140-diagnosis.md` (row 017-41, W1)

Throwaway. Nothing here ships or is imported by product code or tests. Every
probe reads a project (here a checkout of the cezar repository, oxlint 1.90.0,
one local TypeScript JS plugin with about 50 rules) and writes nothing to it or
to any Squeal store. Starvation is emulated with a CPU quota, a busy daemon
with `Atomics.wait` (asleep, no CPU). Run each with a `timeout`.

| Probe | What it does | Output |
|---|---|---|
| `child-cost.mjs <root> [--only k,...] [--wrap "<prefix>"]` | Runs each child the provider starts (`--print-config`, `--debug files` on 16 paths and on one 128 KiB chunk, a 1-file and a 16-file `--format json` part), with and without the product's preload (`PRELOAD_SOURCE` read from `src`), under `/usr/bin/time` | `idle.jsonl`; with `--wrap "systemd-run --user --scope -q -p CPUQuota=N%"`: `quota-run.jsonl` |
| `block-loop.mjs <root> <startMs> <blockMs> [files]` | The product's `runInGroup` (`src/.../spawn.ts`, unchanged) runs one part with the 5 s guard while the parent's main thread sleeps | `block-loop.jsonl` |
| `provider-repro.mjs <root>` | The released 0.1.759 provider (exported from the installed bundle, blob checked against the tag) through a warm and a cold sequence, some steps with the main thread asleep 0.1 to 5.3 s; a config cache that never hits | `provider-repro.jsonl` |
| `policies.mjs <root> [cases] [policies]` | Four guard policies (copies of `runInGroup` with one change each) against five cases: normal, blocked loop, 10 % quota, a plugin that spins, a plugin that sleeps | `policies.jsonl` |

Commands as run (from this folder, Node 26.13.0):

```sh
cat /proc/loadavg
timeout 300 node child-cost.mjs ~/projects/cezar
timeout 200 node child-cost.mjs ~/projects/cezar --only lint-16,print-config --wrap "systemd-run --user --scope -q -p CPUQuota=50%"   # also 25, 15, 10
timeout 60 node block-loop.mjs ~/projects/cezar 100 5200 1   # also "0 0 1", "100 4700 1", "2000 3200 16", "100 5200 16"
timeout 150 node provider-repro.mjs ~/projects/cezar
timeout 200 node policies.mjs ~/projects/cezar normal,blocked,starved,sleep,spin
```

`--disable-warning=ExperimentalWarning` was passed to each. Paths under the
home folder are written `~` in the outputs.

# Probes: ci-export-uncertified (throwaway)

Throwaway probes for `../../ci-export-uncertified.md`. Not product code, not tests; nothing imports them.

- `run.sh` and `fixture/`: the smallest reproduction. One Vitest project, `a.test.ts` alone (control) and with `b.test.ts`, a test that starts one child whose env names another recording (`SQUEAL_CI_RECORD`). Each case runs under `squeal ci record` (from a Squeal checkout's sources under tsx, `SQUEAL_SRC`) and `squeal ci export`. Run: `SQUEAL_SRC=<checkout with pnpm install> ./run.sh`. It works in a temp directory it removes.
- `certifier-instrument.patch`: a local patch to `src/core/ci/export-inputs.ts` (candidate 0.1.804, `509b0b8f43`) that appends one NDJSON line per keyed file to `$PROBE_OUT`: the holder, the part's `touched` and evidence size, and each uncertified input with its reason (`inputsHere`, the same function `FileReuse.certify` calls). Applied in a throwaway worktree only, never committed to `src/`.
- `tally.mjs`: tallies that NDJSON. `tally-actual.txt` is its output on run 48922438488's seven parts; `tally-counterfactual.txt` on the same parts with `touched: "all"` replaced by `[]`.

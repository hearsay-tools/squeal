# Throwaway S5 messages probes

These scripts compare stable built from `squeal--v0.1.812` (`ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`) with the published `squeal--v0.2.0-beta.255` archive. SHA256: `dcb2e99334222151be859da99049716fbebddfbb3b1baeb7c45c7e85a6adfdce`.

They ran on Ubuntu 24.04, Node 26.15.1, in GitHub Actions. `workflow.yml` preserves the temporary job, which was installed inside `.github/workflows/rust.yml` on the probe branch, then restored. Run only on an isolated CI branch. The stable checkout needs its frozen pnpm dependencies and build. The beta archive must be checksum-verified before execution.

```sh
export GIT_NO_REPLACE_OBJECTS=1
python3 paired.py <stable-checkout>/plugins/claude-code/dist/cli/squeal.mjs <beta-unpacked>/bin/squeal <output-directory>
python3 auxiliary.py <stable-checkout>/plugins/claude-code/dist/cli/squeal.mjs <beta-unpacked>/bin/squeal <output-directory>
```

`TMPDIR` must name the probe's own scratch directory. Scripts isolate HOME, XDG paths, plugin data and a new repository there, execute a real daemon/checkpoint smoke before comparison, stop both daemons and remove their exact fixture directory. Auxiliary SQLite reads use separate short read-only processes. No container consent is given and no Docker runs.

Saved observations preserve each command's arguments, exit code, stdout and stderr. Fixture roots are replaced with `<fixture>` and entry points with `<entry>`; these are probe data, not agent session transcripts. Raw Actions logs were read but are not committed because they include runner paths.

| Observation file | Probe commit | Actions run | Scope |
| --- | --- | --- | --- |
| `initial-observations.json` | `2d584510bc` | [52679622413](https://github.com/hearsay-tools/squeal/actions/runs/52679622413) | Two code calls; real daemon smoke; PostToolBatch at 2 s and 68 s; incomplete named wait |
| `attended-observations.json` | `b53ea36e47` | [52680597577](https://github.com/hearsay-tools/squeal/actions/runs/52680597577) | Adds UserPromptSubmit; first PostToolBatch 68 s after edit; current `paired.py` |
| `auxiliary-observations.json` | `744fc5a21b` | [52681332733](https://github.com/hearsay-tools/squeal/actions/runs/52681332733) | Feed metadata before/after 20 s; container target a -> b -> none |

`inventory.mjs <stable-source> <beta-source> <output-directory>` uses the repository's TypeScript AST API to collect literal and dynamic title templates; the beta argument is reserved. It is an inventory aid, not a proof of behaviour. `inventory-exclusions.json` lists the 18 constructor calls manually excluded from these seven folders. The full classified inventory is `../../stable-02-titles-messages.jsonl`.

A successful workflow wrapper is not parity. Read the per-command results and the experiment limits in `../../stable-02-titles-messages.md`. In particular, running-file waits do not exercise an accepted unclaimed request, and the 68 s fixture proves late-alert silence but did not make stable emit hung wording.

In the JSON files `<stable-home>` and `<beta-home>` stand for the home folder of each private fixture.

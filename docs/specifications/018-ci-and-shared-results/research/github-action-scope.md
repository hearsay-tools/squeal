# What should Squeal standardize in GitHub Actions?

2026-12-12. **Inferred, Squeal 0.1.806:** Keep the setup action. Standardize the handoff from selection to test jobs first. A second CLI installer or a separate `uses:` for each CLI verb would leave most of the workflow work to the caller.

| Question | Finding | Evidence |
| --- | --- | --- |
| Does Squeal ship an action? | Yes. `hearsay-tools/squeal/ci@v0` adds the CLI to the job's `PATH` and sets the node:test reporter. It declares no inputs or outputs. Later `run:` steps run the commands. | Read in source code, 0.1.806: `ci/action.yml`, `ci/setup.sh`, `ci/bin/squeal`. |
| Where can a caller get selection wrong? | Without an export the planner reported **zero selected files and four required shards**. Skipping on `selected_count == 0` would skip the full suite. | Verified by experiment, 0.1.806, Node 26.13.0, below. |
| Can a workflow infer publication from a green step? | No. On a pull request the CLI refused to publish. The action wrapper warned and exited 0. | Verified by experiment, 0.1.806, below. |
| What does Squeal's own workflow need? | A project-specific split, parts from multiple commands, a read-only export job and a separate write-enabled publish job. | Read in source code, main `efd7b48c89`: `.github/workflows/ci.yml`, jobs `node22`, `squeal-export`, `squeal-publish`. |
| Can one composite action own this job graph? | No. A composite groups steps in a job. A reusable workflow can define several jobs. | Read in official docs, GitHub.com, 2026-12-12: [Reusable workflows versus composite actions](https://docs.github.com/en/actions/concepts/workflows-and-actions/reusing-workflow-configurations#reusable-workflows-versus-composite-actions). |

## Probe

**Verified by experiment, 0.1.806.** `git ls-remote origin refs/tags/v0` returned `302a853fbd3a56f37144a6f23a325c7df82f86f7`. Extracted `ci/`, `package.json` and `plugins/claude-code/dist/cli/squeal.mjs` at that commit. Ran `sh ../ci/setup.sh` with scratch GitHub path and environment files from a new repository with one empty commit and no remote. Used the wrapper directly:

```sh
GITHUB_OUTPUT="$PWD/outputs" ../ci/bin/squeal ci select --base HEAD \
  --runner vitest --target-seconds 300 --max-shards 4 --out plan.json --github-output
GITHUB_EVENT_NAME=pull_request ../ci/bin/squeal ci publish no-such-file.json.gz
```

The manifest gave `reasons: ["no-export"]`. The step outputs were:

```text
full=true
selected_count=0
shard_count=4
matrix={"shard":[1,2,3,4]}
export_commits=
```

The second command reported `published nothing` before reading the file. The wrapper reported the CLI's exit 1 as a warning and returned 0. No hosted job, artifact transfer or remote write was attempted.

## Recommendation

**Inferred, 0.1.806, from the probes, the README's PR recipe and spec 018 D13, D20, D38 and D42.** Start with a thin planning action that produces the existing outputs and uploads one manifest. All shards should consume that same plan, even if a newer baseline appears during the run. Show the zero-shard guard and required check together in the example. Keep the project's test command and exit status visible. A helper for collecting parts and exporting is a second opportunity. Keep publication explicit, restricted to trusted runs, and distinguish a skipped publication from a successful one.

A reusable workflow is worth considering if several callers want the same jobs. The tradeoff is less YAML versus having to accommodate their different runners, installs, test splits and permission policies. Open question: do adopters want to replace the jobs or just stop copying the artifact and output handling? The examples establish the latter work exists, not how many projects would accept the former.

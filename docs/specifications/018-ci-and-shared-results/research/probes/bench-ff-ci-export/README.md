# Throwaway probe: ff-ci input certification

Run **only on a fresh boat.dev sandbox**. This is a functional reproduction, not a benchmark. For scored cells use `bench/boat-run.sh`. From the repository root, stage only the two shipped plugins, the common generator and helpers, and this probe:

```bash
set -eu -o pipefail
probe=docs/specifications/018-ci-and-shared-results/research/probes/bench-ff-ci-export
stage=$(mktemp -d /tmp/ffprobe-XXXXXXXX)
git archive c7ea17bd2f bench/lib.mjs bench/gen-project.mjs | tar -xC "$stage"
for ref in c7ea17bd2f 97829ceaff; do
  mkdir "$stage/$ref"
  git archive "$ref" plugins/claude-code | tar -xC "$stage/$ref" --strip-components=2
done
cp "$probe"/{probe.mjs,setup.sh} "$stage/"
id=$(boat new --type default --no-env --ttl 2100 --name squeal-ff-ci --json | tail -1 | jq -er .id)
echo "$id"
boat push "$id" "$stage" --to /home/user/probe
boat ssh "$id" -- 'cd ~/probe && ls -l */bin/squeal && bash setup.sh'
```

Run the following sequentially (in Squawk, use `hsq job start` and a process wait for each long command). Keep the ID of this sandbox for cleanup.

```bash
boat ssh "$id" -- 'cd ~/probe && node probe.mjs c7ea17bd2f 810-immediate && node probe.mjs c7ea17bd2f 810-settled'
boat ssh "$id" -- 'cd ~/probe && node probe.mjs 97829ceaff 811-immediate && node probe.mjs 97829ceaff 811-settled'
```

Each label gets a new directory, HOME, temporary directory, daemon and checkout. `settled` adds 2,200 ms after the upstream commit and dependency copy, before `ci record`. No test override. The main daemon starts with lookup only. No local full run, scripted session or scoring. **Immediate is timing-dependent**: on a slower setup even the first read may be old enough. Compare the minimum read ages per path, not command duration.

Inspect `<label>/parts/`, `reads.ndjson`, step logs and (on success) `status.json` inside `~/probe` on the sandbox. The probe holds read-only handles to the hook files across cleanup and saves their lines after recording. `groups` compares their first signature ages with the part's `touched` and `evidence` paths. The negative control edits only the upstream checkout after the positive round trip. Keep these raw files private. After inspection delete only this sandbox:

```bash
boat delete "$id" --yes
```

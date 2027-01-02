# Write a scene in ten minutes

A scene is one file that says what an agent does and which numbers to keep. The rest is done for you: the project, the packages, stable beside your versions on one machine, and the checks that the run means anything.

```sh
bench/d17/run.sh <commit or beta tag> --scene my-scene.mjs --base squeal--v0.2.0-beta.267 --pairs 2
```

The file may lie anywhere. A pushed commit that was never built is built in the run: 6 minutes the first time, and kept for three days. Commit changes of `bench/` first. Without `--base` there are two versions: stable and yours.

```js
export default {
  files: 20,                       // 20 test files; test(i) imports module(i), all import src/core.js
  async run(s) {
    const { agent } = s;
    await agent.squeal("run", "--all", "--wait", 120_000);
    const since = Date.now();
    await agent.edit(...s.module(3, true));                       // broken: test 3 must fail
    const told = await agent.work(30_000, { until: (text) => text.includes("FAIL") });
    s.planted("module 3 broken", told !== null);                  // your scene sees a fault
    s.row("edit until its result", s.results(since).get(s.test(3)) / 1000);
    await agent.edit(...s.module(3));
    const held = await agent.stop();                              // goes on and stops again while it is held
    s.row("Stop held the agent", held.length);
  },
};
```

- **The agent** (`agent.mjs`): `prompt`, `edit`, `look`, `tool`, `squeal`, `work` (goes on, one look a second), `stop`, `rest` (idle, and wakes when Squeal wakes it), `commit`. Every text it reads is in the output with its time. `s.another("name")` is a second agent in its own worktree.
- **The project**: `runner` (`vitest`, `jest`, `node-test`), `files`, `tools` (npm packages), `config(s)` for `squeal.config.json`, `write(s)` to change files before the first commit.
- **The numbers**: `s.row(name, number, yes or no, or null)`. `null` says that it never came. `s.until(look, ms)` gives seconds or `null`, `s.results(since)` the time of each stored result.
- **Output**: one line for each name with all raw values, and `rows.json` with `scene, arm, pair, name, value, at, steal, machine`. Compare hook ratios only between runs on the same processor.

**SAYS NOTHING** (exit 3) stands above the numbers when:

- a version has no rows or other rows than the rest, ended early, or a number never came in any version;
- a planted fault was not seen. The kit breaks test 0 at the end by itself, and repairs it: that gives the last row. If its result does not come by `status --wait`, give `ask: (path) => ["run", "suite", path, "--wait", 60000]`. `ownPlant: true` leaves it out, and then `s.planted` is yours;
- another program answered than the package under test;
- less than 3 GB of disk were left, or `SQUEAL_PEER_NODE` names no Node.

It says so also when a version really misses the planted fault: then read that line, it is your finding. Different numbers are no fault and change no exit code.

| Scene | What it shows |
| --- | --- |
| `writer.mjs` | a program writes into an ignored folder that a test lists; when all is current after its end |
| `teardown.mjs` | a global setup that one process at a time can have, two batches, and an edit that cuts the first |
| `queued.mjs` | an edited test behind a slow one of an earlier edit, and what `status` says |
| `setup.mjs` | a global setup that fails once and works 5 s later; what runs by itself, and after an unrelated edit |
| `waiting.mjs` | twelve agents that do not wait for their `status --wait`; tips over only on a slow machine |

Not covered: pytest, containers, tests on another machine, macOS, other harnesses than Claude Code. The table of D17 has its own [README](../README.md).

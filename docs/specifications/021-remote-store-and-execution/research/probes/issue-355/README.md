# Issue 355 probes

Throwaway research fixture. Run from the repository root with installed pnpm dependencies:

```sh
pnpm exec tsx docs/specifications/021-remote-store-and-execution/research/probes/issue-355/log-lifetime.mjs
```

The probe calls production `runNodeTest` and `createTreeHost` against its own temporary directory. It contacts no daemon or remote, edits no shared artifacts, and removes its directory afterwards. A passing test supplies real graph files.

The sequential control collects logs successfully. The controlled overlap pauses `fs.promises.readFile` at one graph file, then calls production `runDir` for another run. Production cleanup, not the probe, deletes the old run. Releasing the read demonstrates its ENOENT. Ten further overlaps have no held read and measure whether that timing occurs naturally on this host. This establishes a local artifact-lifetime race, not a reproduction on the deployed remote.

Recorded on 2026-12-03, Squeal 0.1.741 sources at `812a16c7fa4279e459e551bdae22e5d95b925fd8`, Node v26.13.0; command exited 0:

```json
{"case":"sequential-control","end":"completed","checks":1,"logs":7}
{"case":"controlled-overlap","runnerEnd":"completed","checks":1,"graphStillExists":false,"code":"ENOENT","syscall":"open","missing":"<scratch>/runs/1743832-held-read/node-test/root%3Atest%3Aunit/graph-0-1743899.ndjson"}
{"case":"ungated-overlap","trials":10,"failures":0,"errors":[]}
```

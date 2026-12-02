# Issue 351 throwaway probe

This is a source-level decision probe, not a live remote reproduction or a product test. It imports the checkout's actual `WaitAsks`, unknown-reason writer, remote-summary writer and status decision table, with a tiny in-memory store. No daemon, socket, runner or remote is started. It does not modify a real store.

Run from the repository root with the installed Node 22.19.0 (its TypeScript transform supports the source's parameter properties):

```sh
~/.nvm/versions/node/v22.19.0/bin/node --experimental-transform-types docs/specifications/011-core/research/probes/issue-351/probe.mjs
```

`result.json` is stdout from the 2026-12-02 run against Squeal 0.1.741, commit `c9e5cf6f90582d157cc5a92e453ccc60064656b6`. Exit 0. Node printed its experimental TypeScript and SQLite warnings to stderr. The module graph imports SQLite, but this probe opens no database. No dependencies were installed by this research task.

The fixture gives a keyed unknown file a structured `not-planned/unreachable` reason, a pending retry, no queued/running file, and an awake remote summary. It checks the wait before its deadline, at its deadline, and after `outageTriedAt` acknowledges this wait's attempt. It also checks ended-request exclusion and the distinction between `unreachable` and `not connected` recovery.

The fixture assumes the daemon has not acknowledged the retry. It cannot prove how a real handover reaches that state or whether the reported incident did so. It supplies `settled` as the ordinary file-class decision to isolate the extra retry hold. It does not measure a 60-second wall-clock wait.

# Issue 346 stop probe

Throwaway research fixture. It runs the released CLI against a synthetic Unix socket in a disposable Git repository. The socket acknowledges a first stop, changes its ping phase to `stopping`, and keeps answering until both CLI commands finish. It then closes so a third stop checks the already-stopped path. It starts no daemon, provisions no machine, and sends no signals to existing processes. Each child has a 70 s safety limit; temporary files are removed afterwards.

From the repository root:

```sh
node docs/specifications/011-core/research/probes/issue-346/stop.mjs "$HOME/.codex/plugins/data/squeal-hearsay/versions/0.1.704/dist/cli/squeal.mjs"
```

Requires Node, Git and that installed CLI bundle. The optional argument may name another CLI bundle; its hash is printed. The initial run used the same file at `research/probes/issue-346/stop.mjs` before it was moved under this owning spec. Results are in `../../issue-346.md`.

This verifies the CLI's repeated wait and timeout only. The server is a controlled substitute for a daemon delayed in shutdown, so it cannot identify an Agent37 acquire or cleanup defect.

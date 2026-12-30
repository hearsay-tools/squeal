# S1 throwaway probes

Use one fresh, isolated GitHub machine per `path.py` case, **never** a host with Squeal installations or sessions. The installer stops writers. `codex` sets up trust only in its disposable home. No login, inherited configuration, live project or harness required. `kill-*` deliberately terminates the installer before retrying it.

From the repository root on Ubuntu 24.04 x64 with Node 26.13.0 and the Actions runner's temporary directory:

```sh
export GIT_NO_REPLACE_OBJECTS=1 TMPDIR="$RUNNER_TEMP"
python3 -u docs/specifications/032-rust-core/research/probes/stable-02-update-path/path.py closed
```

- Cases: `control` (812 only), `restart` (812 cold restart), `closed`, `fill` (checkpoint twice before edits), `open` (remember 812 commands), `open-reload` (reread on each event), `open-new` (remember 255 commands on rollback), `249`, `250`, `254`, `249via`, `250via`, `codex`. Put `@openai/codex@0.179.0` on PATH for `codex`. For `closed` on macOS 26 arm64 install `@parcel/watcher@2.6.0` in `$RUNNER_TEMP/tools` with `pnpm add --ignore-scripts` first.
- Append one suffix to `kill-`: `archive`, `stopping`, `pending.json`, `staging`, `versions@0.2.0-beta.255`, `bin@squeal`, `0.1.812@bin@squeal`, `0.1.812@bin@squeal-launcher`, `hooks@claude-code`, `hooks@run`, `hooks@hooks.json`, `previous.json`, `native@current`, `installed`, `complete`. `cut.cjs` matches the completed operation, `@` means `/`. Look for `interrupted at` and `after kill`. A zero exit alone proves nothing.
- Read `heads` (message counts), status exits, `STORE` (known states, result key prefixes and run ID suffixes, revision:file:completion, stored daemon versions), restoration and integrity lines. `codexhooks.mjs` reports the trust field from Codex, not a conclusion based on a hash prefix.

`size.py` is separate. Only on the disposable machine of an authorized `bench/beta-check/boat-run.sh --snapshot` run at `aa3f354956`, start `python3 -u -` with the file on stdin over `boat ssh` during setup. It stats the copy and exits at the driver's finish marker. Samples: elapsed seconds, epoch ms, native link present, bytes [main, code, lint, combined WAL], optional short read-only process [main free pages, worktrees, results, last used over seven days ago, prune stamp], CPU ticks [total, steal]. The first trial also read counts at activation and had no CPU sample. Never commit guest data or logs.

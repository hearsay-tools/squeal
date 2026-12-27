FAIL d8549cc654b1fa48b2a0628e4c0561e6640d868b
- Invariants: no-second-run proof requires every process, thread, child and descendant call to agree on absence; aliases, listings, unseen readers, missing reports and end-state changes invalidate it.
- Blocker: a fresh Vitest/Jest test first observed a missing name, then an unrecorded helper created and removed it through fs.watch before return; head saved a current pass while the plain runner failed and base reran.
- The same wrong pass reproduced with realpathSync.native, shell/Python helpers, a SIGKILL child, truncated child output, worker-thread disagreement and require.resolve; the base control retained the rerun.
- Two-worktree edit/create/rename/delete controls produced the expected affected-tree reruns; sibling worktree state did not justify the head pass.
- Vitest, Jest and node:test probes covered promises, callbacks, streams, import, listing, stat, relative/trailing/case spellings, symlink parents and grandchildren; node:test also accepted the watch pass.
- Rebuilt head/base bundles and release binaries; frozen install, lint, typecheck, build, focused Rust assembly and recorder/gate tests passed.
- Five 48-file timing runs showed head extra starts 0/48 versus base 48/48; this performance result does not offset the wrong-pass blocker.
- No full repository suite or macOS run; affected Squeal status remained unavailable during the review.

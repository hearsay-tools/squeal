PASS b047ffe4805d9266c543d04892d96076134ed3a0

# 032-899: third review

Zero blockers in `79ab859465..b047ffe480`. `before/files.rs` now requires the matching project's directory for a filtered selection. A known empty string still means the worktree root. Unfiltered commands bypass that lookup.

Replayed both cases from `row-899-b.md` in an isolated Linux boat sandbox. Claude Code PreToolUse left each command runnable twice:

- `vitest run side`, rebuilt host, `test.dir: ".."` in `bboutside2`: plain Vitest ran seven files. Only `app/x/side.test.mjs` was current; the other six were unknown.
- `vitest run ap`, checked-in host without the field, `test.dir: "app"`: plain Vitest ran only `app/mid/app/t/a.test.mjs`. The rebuilt host answered for precisely that file.

In 22 fresh sessions, all 13 denials named exactly the current files in plain Vitest 5.0.3's JSON report. Controls included unfiltered, relative, absolute, uppercase, multiple and unmatched filters with `app` and the default root.

`cargo build --locked -p squeal-cli -j 7` succeeded. All four `/proc/<pid>/exe` SHA-256 values matched `210df369638b02281e4343882ce55e5b4844ada1dd21512e1737ee2fa977264c` (`0.2.0-beta.81`). Host SHA-256: rebuilt `3ac813a08ce67d92909d5db3049bef665c42250408bb64e394e165e7a084050f`, checked-in `cffa16576a7ad4df26c15f38ed786edef3f6d596472bc2656ff01ec20795211c`.

`pnpm install --frozen-lockfile`, `pnpm run build`, lint (three warnings, two infos) and typecheck succeeded. As in round two, build changed 11 generated files; saved the rebuilt host separately and restored the sandbox tree. `gh run list --commit <head>` returned `[]`. No full suite, benchmark or repeat of the rollback matrix.

`cargo test --locked -p squeal-hooks --test hooks before` passed 18 tests; `SQUEAL_NODE=<node26> cargo test --locked -p squeal-daemon --test hooks_and_settlement commands -- --include-ignored` passed six. Final sandbox source status clean.

`squeal status --wait 60000 docs/specifications/032-rust-core/reviews/row-899-c.md` exited 3 after 60 s: remote dormant, tests not listed, no verdict for the findings file.

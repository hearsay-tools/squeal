# Case 53

Preserved fixture of independent review run 52725801526, artifact `1196-random_case-53`.
The only substitution is the private external execution-counter filename. Vitest is 4.1.12, Node 26.
Both projects select the same test path. Each writes its own environment value, then expects 1.
The 40 ms waits on either side of the computed import are part of the original fixture.

Use a new private directory under your own `TMPDIR`. Copy these files into its `repo/` child.
Create `repo/app/gen/`. Render `app/a.test.mjs.in` as `app/a.test.mjs`, replacing
`__REVIEW_COUNTER__` with the absolute path of `runs` beside `repo/`, then remove the template.
Symlink `repo/node_modules` to a separate pnpm installation of Vitest 4.1.12.
Initialize and commit the fixture with Git. Do not track `app/gen/`.
Use that private parent as `HOME`, `TMPDIR` and `XDG_RUNTIME_DIR`. Set `GIT_NO_REPLACE_OBJECTS=1`,
`SQUEAL_NO_UPDATE=1`, `SQUEAL_BIN` to the chosen native binary and `SQUEAL_RUNNER_HOST` to its
matching built `dist/cli/squeal.mjs`. Build head and base independently with the release profile.

1. Run `squeal start`. Deliver a Claude Code `PostToolUse` hook, then wait for the store to settle.
2. Record current-key test rows, `squeal status --json` and hook output.
3. Rewrite the test with identical bytes; deliver a hook and wait again. In the original random
   generator, changing its `value` argument has no effect on this environment-driven scenario.
4. Write `export default 3` into `app/gen/built.mjs`; deliver a hook and wait again.
5. For each stage and project, copy the project without `.git`, `node_modules` or `.cache` to a
   fresh directory. Link the same dependencies there and run plain Vitest from cold:
   `node node_modules/vitest/vitest.mjs run app/a.test.mjs --project two --reporter=json`.
   Compare the named `generated` test with its saved current-key outcome. Project `two` fails
   with `expected 2 to be 1`. Stop the daemon and remove only the private directory you created.

The original hook input is JSON with `hook_event_name: "PostToolUse"`,
`session_id: "review1196"`, `cwd` set to the private repository, `tool_name: "Bash"`,
and `tool_input: {"command":"true"}`. Pass it on stdin to
`squeal hook claude-code post-tool-use`.

The current-key query joins `test_file_keys` to `checks` by project and path, then `results`
by check id and `results.key = test_file_keys.key`; restrict to the fixture worktree and
`checks.kind = 'test'`. Do not mistake a historical result for a current saved pass.
The mismatch is intermittent. Repeat with fresh private projects; the eight-replay control
found it five times. Raw artifacts preserve SQLite tables, hook text and cold JSON reports.

Isolation control: set `isolate: true` both globally and inside each inline project.
Sequential control: set global and project `maxWorkers: 1` and `fileParallelism: false`,
and project `sequence.groupOrder` to 0 for `one`, 1 for `two`.
Cold joint control: run plain Vitest without `--project`, always in a new private project.

[evidence.json](evidence.json) preserves the original current-key rows and cold assertion
summaries, plus the replay and isolation/order controls. It contains validation evidence,
not an agent session recording. Raw reports remain attached to the named GitHub runs.

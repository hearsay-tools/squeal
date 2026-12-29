# Edits of env files under a running daemon

**Answer: the beta and stable do the same. After an edit of an env file that Vite or the config reads, both keep the old pass, in every form and every round.** No regression of the beta. In one form (an alias) the beta heals with a restart and stable does not.

Compared: the published Linux package of `0.2.0-beta.242` (`055be0f6a9`) and stable from its tag `squeal--v0.1.812` (`ace84ed8f3`). Vitest 5.0.3 with Vite 8.4.0, Node 26. Runs 52281284122 and 52283444925 on GitHub's machines, each version with folders and a store of its own. Plain Vitest failed the test after the edit in every round.

## What stays after the edit

Read after the daemon settled, at least 6 seconds after the edit. The answers are equal in both versions:

- `squeal status`: "Known failures: 0; all 2 test files current", exit 0.
- The hooks after a tool batch and at Stop: silent.
- `squeal status --wait 60000 <env file>`: exit 3. For a file that Git tracks: "No verdict: no test file's closure holds .env". It is the only sign, and only for somebody who names the file.
- `squeal run --all --wait`: exit 0, "2 already current, 0 run now".

## Table

Each cell: does the old pass stay, and in how many rounds. "Heals with" is the same for all rounds of a cell. Tried ways: `run --all`, `run --all --force`, an edit of a source file (first one the test does not import, then one it does), `squeal stop` and `start`. At least four rounds of each way, so 16 edits or more in a cell.

| Form, and the file that changes | Beta: old pass stays | Stable: old pass stays | Beta heals with | Stable heals with |
| --- | --- | --- | --- | --- |
| 1. `import.meta.env`, no config: `.env` | yes, 16 of 16 | yes, 16 of 16 | stop and start | stop and start |
| 1. the same: `.env.test` | yes, 16 of 16 | yes, 16 of 16 | stop and start | stop and start |
| 1. the same: `.env.local` | yes, 24 of 24 | yes, 17 of 17 | stop and start | stop and start |
| 1. the same: `.env.test.local` | yes, 24 of 24 | yes, 17 of 17 | stop and start | stop and start |
| 2. `loadEnv` gives `test.env`: `.env` | yes, 16 of 16 | yes, 16 of 16 | stop and start | stop and start |
| 2. the same: `.env.test` | yes, 16 of 16 | yes, 16 of 16 | stop and start | stop and start |
| 2. the same: `.env.local` | yes, 24 of 24 | yes, 17 of 17 | stop and start | stop and start |
| 2. the same: `.env.test.local` | yes, 24 of 24 | yes, 16 of 16 | stop and start | stop and start |
| 3. `loadEnv` gives `define` | yes, 16 of 16 | yes, 16 of 16 | stop and start | stop and start |
| 3. `loadEnv` gives a plugin option | yes, 16 of 16 | yes, 16 of 16 | none of the four | none of the four |
| 4. `loadEnv` picks an alias | yes, 16 of 16 | yes, 16 of 16 | stop and start | none of the four |
| 5. the config reads the file with `readFileSync` into `test.env` | yes, 16 of 16 | yes, 16 of 16 | stop and start | stop and start |
| 5. the config has `import 'dotenv/config'` | yes, 16 of 16 | yes, 16 of 16 | none of the four | none of the four |
| 6. form 1, `.env.test` created | yes, 16 of 16 | yes, 16 of 16 | stop and start | stop and start |
| 6. form 1, `.env.local` created | yes, 24 of 24 | yes, 17 of 17 | stop and start | stop and start |
| 6. form 1, `.env.test` deleted | yes, 16 of 16 | yes, 16 of 16 | stop and start | stop and start |
| 6. form 1, `.env.local` deleted | yes, 16 of 16 | yes, 16 of 16 | stop and start | stop and start |
| 6. form 2, `.env.test` created | yes, 16 of 16 | yes, 16 of 16 | stop and start | stop and start |
| 6. form 2, `.env.local` created | yes, 24 of 24 | yes, 16 of 16 | stop and start | stop and start |
| 6. form 2, `.env.test` deleted | yes, 16 of 16 | yes, 16 of 16 | stop and start | stop and start |
| 6. form 2, `.env.local` deleted | yes, 16 of 16 | yes, 16 of 16 | stop and start | stop and start |

Six `.local` rows have other totals: stable met a time limit in the first run (cause 2 below), and the second run added rounds for both versions.

More rounds, the same result in both versions:

- Vitest 4.1.10, forms 1 and 2 with `.env.test`: 16 of 16 in each version, healed by the restart.
- Three minutes without any action, forms 1 and 2 with `.env.test`, one round each: the old pass still stands.
- Squeal's default settings instead of `baseline.onStart: lookup-then-run-missing`, forms 1 and 2 with `.env.test`: 16 of 16. A restart then does not run the test. It takes the pass back: `status` says "not current: 2 of 2 test files (2 stale)" (one run each). No failure is told until something runs the test.
- For comparison, not asked for: `import 'dotenv/config'` in a setup file. The read is then in the test's own process. Both versions tell the failure at once, 16 of 16.

## Three things that a repair must cover

**1. The running Vitest keeps the old values.** `src/runners/vitest/project.ts`, `recreateTriggers`: a new Vitest is made for the config files, their `configFileDependencies` and the global setup (and in `adapter.ts` for lockfiles and tsconfigs). Env files are in none of these. Vite restarts its own server for them too (`handleHMRUpdate`): `.env`, `.env.local`, `.env.<mode>` and `.env.<mode>.local` in `envDir`, there or not. This is why `--force` and an edit of an imported file do not help: the test runs again, with the old value, and passes again. The new result looks fresh and is wrong.

**2. An edit of a file that Git ignores makes no revision.** For `.env.local` and `.env.test.local` the revision stayed 0 after the edit in both versions, also when the file was created or deleted. For tracked files it went to 1. So the runner is not asked at all, and a longer list in `recreateTriggers` alone does not repair the `.local` files. By code (`keying/NOTES.md`) an ignored path is seen only when something observed it. In stable `status --wait` on an edited or created `.local` file also waits its whole 60 seconds and says that Squeal "has not listed" it. The beta answers at once.

**3. For a plugin option and for `dotenv/config` in the config, the value is not in the key.** The key of the test was the same before the edit, after it and after a restart, in both versions. A restart finds the old pass again. Only a restart followed by `run --all --force` told the failure. Then the opposite happens: with the env file right again and a new daemon, the old failure stands, for a test that passes. One local run for each form and version. A new Vitest alone does not repair these two.

The key holds the config that tests receive (`canonicalConfig` in `environment.ts`). `import.meta.env`, `test.env` and `define` change that key, as a restart shows. An option of a plugin, and a variable that the config puts in `process.env`, do not. The text of the env files in the environment part of the key would cover every form that reads one of the four files. A config that reads a file of another name would stay open, also for a name that `loadEnv` gets from another `mode` or folder.

For the alias (form 4) stable's key stays the same too, and the beta's changes after the restart. Why they differ was not looked up.

Causes 1 and 2 are read from the code and fit all rounds. No repair was tried.

## Not tested

- `projects` with an `envDir` or a mode of their own, `envDir: false`, and a changed `envDir`.
- Several worktrees. The keys of cause 3 suggest that a pass can come from another worktree with another env file.
- Jest, pytest and node:test.
- macOS.
- A session with a real agent. The hooks were called as the plugin calls them.
- An env file that changes while a test runs.

## Run it again

On branch `cez/60735288-rev-1082b-env`, `probes/env-file-edits/`: `forms.mjs` has the forms, `probe.mjs` does the rounds. Prepare a folder with `vitest`, `vite` and `dotenv` 16.4.7 installed and a `.gitignore` for `.env.local` and `.env.*.local`. Then:

    HEAL=all,force,source,restart node probe.mjs <beta|stable> <package folder> <prepared folder> <form> <rounds> <out.jsonl>

`HEAL` also takes `restartforce` and `wait`. `DEFAULTS=1` uses Squeal's default settings. Every run has its own `HOME`, `XDG_*` folders and store. The two runs used the first commit of the probe. Later it also got `restartforce`, the key in each row and a longer wait after a start, which the local runs used. The workflow on this branch is for the probe only and is never to be integrated.

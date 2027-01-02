# 032-1170: installer merge and retained beta

**Ownership rule.** A version owns the files that match its verified bundle or its recorded installation, not everything in the directory. Install can reuse an empty directory or adopt matching files. Update may replace an entry whose original it saves in `previous.json`. User files, including edits to settings outside Squeal's registration, must survive live or as exact originals. A folder with such originals cannot be adopted wholesale. Rollback must verify the retained version, switch the launchers together and return those originals in the departing Pi and OpenCode folders. Folders without originals may stay for open sessions. The older 0.1.812 distribution must match the tagged inventory, not merely itself. Uninstall restores originals, subtracts Squeal's registrations and removes matching owned files, not user changes.

**PASS after coordinator ruling, `94e9016f997bc5c285ad6ee496f4e2ed07fc5975`.** Zero outstanding blockers. One proven wrong-target FAIL accepted as a known limit, one accepted retry limit, one repaired blocker. No proven lost user file. Original review: FAIL `e606790f039b09dccb9db30d73ea8019c966756e`. This is not a release proof.

## Verification

- `git rev-parse HEAD` matched each SHA above for its pass. `git show --remerge-diff` on `4d9fb0e066` and `8d04dc254e` shows the two resolutions. The re-review delta is the target record, refusal text, regression test and notes.
- Clean Linux checkouts, runs `52927278320` (original) and `52929270758` (final), drift jobs: `pnpm install --frozen-lockfile`, `pnpm run lint`, `pnpm run typecheck`, `pnpm run build` exited 0. Both checked 5688 files, 16 warnings. `git status --short` empty. `gh run list --commit` showed only Private material, `52880341819` and `52929034374` respectively, both green. No exact-head full-suite result seen.
- `squeal checks` and `squeal status --wait 60000` on the Rust rollback implementation and affected Rust tests: no verdict, exit 3 twice on each head. The remote refused differing installed dependencies. No local builds or test runs.
- My probes used Linux x64 and a new private home per case. Scripts are `scripts/verify1170.py` at the probe commits. Real 0.1.812 installer and OpenCode archive from the tag, published beta.259 and beta.260 installers and binaries. The original 0.2.0 bundle was from `52880331712`, stamp `95418bfb17`: `git diff --exit-code` for `rust` and `src` and `cmp` for the version-stamped installer passed. For the final head `52929270758` built and packaged the release binary with 0.2.0 in the package and installer. Beta.261 was a **fixture** built from beta.260 with that version changed. Download sources were local to the runner.

## FAIL finding: a cached newer beta can be skipped

**Proven, accepted limit.** Run `52930360625`, probe `ea46cdb6fe`, `earlier` failed three times. D12: “Reject an unknown, ambiguous or changed target.” `rust/crates/squeal-cli/src/update/install/rollback.rs:68-78,180-186` records every beta name present on rollback and rejects only a newly appearing name. An unchanged set cannot prove which beta performed the next update. A checksum proves integrity, not that the version was last active.

Three ways to reach beta.259 with beta.260 already cached, using OpenCode and no manual cache edits:

1. Install 0.1.812, install beta.260, roll back to 0.1.812, install beta.259.
2. Install beta.259, update to beta.260, uninstall with the candidate installer, install beta.259 again. The updater's beta.260 bundle stayed.
3. Install beta.260, then beta.259 with their published installers. Neither this case nor case 2 needs TypeScript.

In each case run the candidate `install.sh --opencode` to install 0.2.0, then `squeal update --rollback --yes`. It correctly activates beta.259 and records both betas. Run `squeal update --version 0.2.0-beta.260 --yes` (a **forward** update), verify beta.260, then `squeal update --yes` to 0.2.0. `squeal update --rollback --yes` exits 0, prints `Activated 0.2.0-beta.259` and `--version` confirms beta.259. The previous version was beta.260. This is not just the case of explicitly updating back to an older cached beta.

**Ruling.** The coordinator accepted this as a known limit, not a blocker. No damage was observed, the command names the activated version and the installer can select a chosen beta. Refusing every reused record with other cached betas would also reject ordinary repeat trips. If revisited, distinguish a direct record from a reused one and require evidence of the updater before resolving competing candidates. Do not select by cache order.

- Ordinary trip, **by inspection**: with older betas cached and beta.260 active, 0.2.0 `install.sh` writes beta.260 and its digest (`install.sh:2305-2328`). Rollback selects beta.260 and records the existing set. Updating straight from that beta introduces no new beta. The second rollback accepts the record and selects beta.260 again.
- Different first step, **observed**: several cached betas and the beta's **own updater** to 0.2.0, without a direct record, are refused at the **first** rollback (`rollback.rs:96-134`). This is the intended D12 ambiguity refusal. It is not evidence that the ordinary shell-first trip fails.

## Repaired case and recovery commands

- Run `52927278320` (`6a2b48b13d`): restore just `install.rs` and `install/rollback.rs` from `8d04dc254e` without `52bdf66bfb`. `cargo test --locked -p squeal-cli --test cli update::writers::the_installer_leaves_a_folder_whose_original_file_the_update_keeps -- --exact --nocapture` failed at `writers.rs:236` for Pi. A probe grep expected assertion text instead of the custom message and stopped there. Run `52927703202` (`9cfd527fe8`), same command filtered to `update::writers::`, candidate product: **5 passed, 0 failed**. Both used the runner temporary directory in the test helper.
- `52927703202` then failed the second beta rollback. Install beta.260 Pi, add OpenCode, edit Pi settings, put a 21-byte CRLF `entry.mjs` in `pi/0.2.0` and a 20-byte `package.json` in `opencode/0.2.0`. Update, try `install.sh --pi`, follow its rollback advice, repeat. First rollback restored both. On the second update the released beta left `rollback-target` at `none` and the pin at beta.260. Rollback exited 1, `no retained previous Squeal installation`. Both originals were still in `previous.json`, not live.
- `54e14d6ded` keeps the beta proof. Runs `52929270758` (`95fa7f33d7`) and `52930360625` on the final product: three forward updates, three shell refusals naming both folders, three successful rollbacks to beta.260. Compared live or decoded originals after each step. Both entries and hand-edited settings using `pi/current` were byte-exact on each return. Moving both named folders and retrying the shell install worked. Changing the retained binary yielded `retained Squeal 0.2.0-beta.260 changed; not rolling back`. Restoring its bytes let rollback succeed.
- Tested all three `unclear()` branches: another beta after rollback (260 to fixture 261 and published 259 to 260), no unique recorded checksum (259 then 260 via update), multiple old bundles (259 then 260 via shell). Ambiguous rollback exited 1 and left 0.2.0 active. Ran the printed `install.sh --uninstall` then `install.sh --prerelease --version 0.2.0-beta.<number> --yes` with the candidate script. Uninstall returned the user entries and settings without Squeal's registration. Reinstall selected the requested beta.261 or beta.260, confirmed by `--version`, with the entries intact and user settings preserved.
- `52929270758` was red on two probe comparisons **after** the cycles: removing or re-adding the `packages` field changed its position. The raw bytes show the same user fields. `52930360625` used a hand edit with registration last and passed both checks. No claim that registration rewrites preserve the entire document byte for byte. That run was red only on the three wrong targets above.
- Author's raw log `52928636664` (`975fddd380`, product `54e14d6ded`, circle stamp `54c1b4da2d`): regression red at round 2 on `6864b7373d`, then 126 Linux CLI update tests passed. Mac rollback 9 and switch 3 passed. Three trips each to 0.1.812 and beta.260 succeeded. **Not green overall**: Linux binary update tests 35 passed, 1 failed, `waiting.rs:115`, `a killed one left its socket`. Cause unverified, outside the repair delta.

## Other original-head checks

- `52927703202` and `52928360283` (`ef1d230f95`): 0.1.812 OpenCode, hand edit settings, shell upgrade adding Pi, rollback, update, second rollback to 0.1.812, reinstall, uninstall. User documents intact and launcher gone. Separate branch after the second update: edit tracked OpenCode entry, uninstall refused, edit intact and 0.2.0 still active. From beta OpenCode, add Pi via 0.2.0 shell, edit both plugin files, update, roll back, uninstall: both live originals survived. Direct uninstall after a beta Pi update also restored entry and settings.
- `52928360283`: delayed rename exits with `strace`, sent SIGKILL to the journal owner, then repeated the installed `squeal update --rollback --yes`. After journal creation, after the Pi original returned and after history moved but before `native/current`, retries exited 0 with beta.260 active, both plugin links correct, pin and history consistent, user bytes intact and no pending journal.
- **Proven, accepted retry limit** (`install.rs:471-482`, `update/mod.rs:182-191`, documented in `e23a82590c`). After `current` moved but with the journal still present, the retry ran the published beta. It repaired the journal then attempted another rollback. With 0.1.812 underneath, exit 0 `Activated TypeScript`, version 0.1.812, beta pin left behind. Without it, exit 1 `no TypeScript launcher backup to restore`, beta active. User bytes survived both. Those two expectations made the run red.
- The resolutions keep clone pins and group completion, including the deleted-clone exclusion and idle waiter handling. `tree()` (`install.sh:2408-2472`) admits hollow folders or verified files, not an unrecorded nonempty retained distribution. The shell reports conflicting folders together (`3134-3135`). Rust calls `give_back` on native rollback (`install.rs:355-357`) to restore originals in the departing folders.

## What the 34 green routes proved

Raw numbered logs of `52923508084` (`5a27b4f8a4`), checked against `scripts/r1170` and the session test. Seven jobs, 34 routes, not 34 distinct scenarios. Linux x64, Linux arm64 and Mac arm64 each ran ten. Mac x64 ran only `freshno`, `fresh`, `five` and `betaupdate`. Counts below are logged checks per route, not test-suite counts.

| Route | Checks | Evidence and limits |
|---|---:|---|
| `freshno` | 2 | Unsupported refusal and unchanged path list, not bytes. |
| `fresh` | 12 | Versions, single registrations, hook failure and recovery, Pi and OpenCode failure in model requests, repeat install and launcher/current gone on uninstall. Not model-request recovery. Antigravity stand-in. |
| `betaupdate` | 7 | 0.1.812 then beta, noninteractive refusal, explicit consent, owner, open-session failure and recovery, one offline rollback. |
| `beta` | 12 | Refresh from beta, owner and use, offline rollback, new session keeps it, forward again. Ends before another rollback. |
| `oldupdate` | 7 | Old updater and first use, native owner, unchanged hook definitions, at least one failure seen. |
| `unsupported` | 6 | Refusal, TypeScript owner and working failure and recovery. |
| `rollback` | 35 | Two cycles **only to 0.1.812**, refresh, pin, owner and failure/recovery. Offline forward accepts either version. Consecutive rollback logged exit 1, still TypeScript. |
| `uninstall` | 2 | Fresh version and owner only. Plugin lookup `KeyError` stopped all three before an explicit uninstall outcome assertion. |
| `three` | 17 | Three idle waiters, switch under 75 s, four sessions see failure and recovery, wake on next failure, owner. |
| `work-waiters` | 11 | Continuous edits, switch under 75 s, owner, three deliveries allowing registration repeat, Codex definitions, new session and recovery. |
| `five` | 37 | Five harnesses, old to new to old to new, shape and actual use. Final counts do not prove exact Pi or OpenCode version. |

## Not tested

No second beta rollback, interrupted rollback or byte comparison of edited files in those 34 routes. My probes did not run live harness sessions, active daemons, real stores, other platforms, other kill windows or a public release download for 0.2.0. Harness discovery used stand-ins. No full suite, release gate or benchmark. The final delta was not a rerun of the original kill matrix or the 34 routes.

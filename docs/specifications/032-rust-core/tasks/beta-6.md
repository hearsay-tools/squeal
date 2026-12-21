# Beta.6: a separate testing release

On 2026-12-21 the operator asked for the shortest path to an internal test
and checkpoints before taking on more change. Keep these local branch tips
fixed. Create a new numbered checkpoint after each independently tested
join and before widening the work. Record its checks and remaining risks.

- `checkpoint/032-r4-reviewed` (`6f326fb8652b40d28c030305910078032ebabfff`):
  [reviewed](../reviews/beta-5-fixes-r4.md), green CI. The six-worktree
  [stress gate](../research/beta-5-validation.md#why-r4-did-not-land) failed.
- `checkpoint/032-r6-01` (`31486de108ba85f5583a67aa1b3ef64719081309`):
  partial hardening, not verified as a whole. Neither R5 nor R6 ships here.

## 421: release preparation

Coordinator: `release/0.2.0-beta.6` at
`6378196b5242b0ba42ef7d002fd2c4943b010198` is R4 plus version literals
only. Include the native updater and matching fixtures: otherwise the
prerelease default points back to beta.5. Keep stable, the hub, main and
existing installations untouched. Stage workflows only. Report exact checks,
known failures and untested cases. Ask before tagging or publishing.

## 422: independent review

Use /reviewer. Review only the 421 SHA against its R4 parent with
`GIT_NO_REPLACE_OBJECTS=1`, not the documentation checkout. Check 032 D15,
installer and updater defaults, mirrors, upgrade, rollback and whether the
version stamp can affect delivery. Distinguish native release blockers from
stable-only packaging gates and pre-existing limitations. Coordinator owns
runs. Report blockers immediately. Commit only `reviews/beta-6.md` here.

## 423: installed package

Use /worker. Follow [the SSH brief](beta-5-remote.md) and R4's
[setup](../research/beta-5-remote-ssh.md) on disposable Boat. Use only the
421 SHA's Linux x64 workflow package and `git show <sha>:install.sh`, with
`--prerelease --version 0.2.0-beta.6 --release-source <directory>` in an
isolated HOME. Check upgrading from a disposable stable launcher, version,
`update --prerelease --check`, automatic failure and hook delivery before
manual intervention, then current fail and recovery across 9 and 62 readers
over real loopback SSH. Verify rollback and cleanup. No managed guests,
credentials, changes on the host or push. Report failures immediately.
Commit only `research/beta-6-package.md` here. Coordinator owns CI.

## Staging record (2026-12-21, not a publication)

[Stamp review](../reviews/beta-6.md) passed for `6378196b52` only. No
worktree changes from R5 or R6 enter that branch. Squeal's path wait in
the separate staging worktree returned 3 (no daemon), so the coordinator
ran the focused checks on disposable Boat with frozen dependencies.

- Node 22.19.0 and 26.13.0 each: `pnpm exec vitest run` on
  `test/cli/install-sh-rust.test.ts`, `test/keys/key-format.test.ts` and
  `test/version-sensitive.test.ts`: 107/107. Rustfmt and shell syntax passed.
- `cargo test --locked -p squeal-cli --test cli --bin squeal -- update::`:
  unit 15/15 each. Three integration cases could not package the 526,640,808
  byte debug binary (256 MiB limit). One additional Node 22 stable store
  socket timeout did not repeat. With debug symbols off and one test thread,
  both Nodes passed 34/37. Three live cases tried to install the beta from a
  stable channel and were refused, as [reviewed](../reviews/beta-6.md).
  On a separate sandbox, adding only `--prerelease` to those test calls
  including the affirmative terminal case gave 4/4 each, including the
  unmodified socket case. This is a control, not a green unmodified suite.
- Private material `50820240380` and bundles `50820239486` passed. Verified
  the exact checkout, all four platforms, all four archive/descriptor pairs
  and their digests with `scripts/package-rust-bundle.ts --verify`. The
  Intel macOS smoke ran under Rosetta. macOS signing is ad hoc, not notarized.
- Rust `50820249507` failed on all three platforms. `record_to_export` and
  (Linux) `raw_paths_keep_endpoints` tried the checkout's committed 0.1.812
  runner host against beta.6. Both versions use protocol 1 but the identity
  guard refused the pair and wrote no export. Rust parity `50820255631`
  showed the same refusal in the kit and withheld-shard export. CLI parity
  was 313/315: the second mismatch was displayed load 2.16 vs 2.27 on four
  CPUs, not a different retry decision. No check was disabled or waived.
- Node 24 and 26 in `50820244195` each failed three tests in
  `test/e2e/shipped-plugin.test.ts` (1,035 passed and 14 skipped). The
  bundled Claude CLI reported 0.1.812, Codex looked for a nonexistent
  beta.6 TypeScript runtime, and its passing baseline timed out. These
  jobs check the marketplace plugins, not the native archive.
- [Installed package verification](../research/beta-6-package.md): the
  Linux x64 package installed over a live stable daemon, notified through
  the installed wrappers, settled all 9 and 62 readers over SSH both
  ways and exported the node:test recording with its own runner host.
  Both rollback paths restored the stable launcher and plugin files. An
  inactive native bundle remained. Stable then ran locally despite the
  SSH setting in one fixture; the reason is unknown.

## Publication

On 2026-12-21 the operator approved this opt-in GitHub prerelease only
(decision 29608). This accepts the reported staging failures and the R4
stress limits for internal testing, not for stable. On six busy worktrees,
three broad edits timed out in five minutes and some notifications were
late or missed their window. Exit 3 means incomplete, not passing.

[Beta.6](https://github.com/hearsay-tools/squeal/releases/tag/squeal--v0.2.0-beta.6)
was published at 14:32:50 UTC. The tag and `checkpoint/032-beta6-published`
point to `6378196b5242b0ba42ef7d002fd2c4943b010198`. Verified the release
is a non-draft prerelease, latest is still 0.1.812 and main and `v0` did
not move. No hub update. Docs drift `50823254535` passed.

Final CI observations (2026-12-21, 14:41 UTC):

- In `50820244195`, Node 22 shard 1 failed the bundle comparison, 2 passed,
  3 had version mismatches, and 4 and 5 had plugin mismatches. The container
  lifecycle test also listed no file. It uses the stable plugin with the
  prerelease root version. The cause of that failure is not established.
  Shard 6 failed the `cli/squeal.mjs` build comparison.
- Both native hook jobs in `50820255631` timed out at 15 minutes after
  repeated failures. The logs do not establish the cause. Both clone daemon jobs also
  timed out at 20 minutes. The logs show fixture barrier timeouts,
  Unavailable and TimedOut. Recheck with the matching runner host before
  assigning a cause. Neither the installed smoke tests nor the source
  review turn this into a passing parity run. See 032-424.

The tagged `install.sh` matched the checkout byte for byte and passed
`sh -n`. SHA-256: `e2e809ebf1dc76ac53aaaa26b59af98adf573f101898e2538d8e729de3af5abf`.
Downloaded the published files again. `sha256sum -c` verified all eight:

```text
0a10d1dd0ebde001ca71b5267a47e88592aa6f200779c9487c6b64247e610c0c  squeal-darwin-arm64.sha256.json
af139ac1db534e7a255d7278cb1e0130e4b7f76d94be11ba1526523b193ff11a  squeal-darwin-arm64.tar.gz
edd6929ff0322bccbc80b9ae280e735d0363515f68b2080433effca3252c0990  squeal-darwin-x64.sha256.json
739e6537c0fab8b8c56813da59c67f23ba3d6530591ecb2b9aa9e7f09cb7496f  squeal-darwin-x64.tar.gz
4c33bd2ce4c0e6797656fb49041320a38cace8b330b33dfd70bd2b2b56baf587  squeal-linux-arm64.sha256.json
95fcc8e8040e6c7b08946771068e726bdc049ff97a1e5e0fe369b79028e76bd2  squeal-linux-arm64.tar.gz
fe866cd86dba3ac275d7163be246b58dd2880c31396db3e303575be6ad8b291b  squeal-linux-x64.sha256.json
8209fda43bb40a0f71026803db2d70d80dd3c86af19f72e98e5d10c077fec418  squeal-linux-x64.tar.gz
```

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

# 030 Manual command execution (`squeal exec`): status

Stage: shipped
Started: 2026-12-07
Shipped: 2026-12-07 (`0.1.779`)

## Decisions so far

- 2026-12-06, the human (task `9930844b`): proposed a stateless manual passthrough command after reviewing multi-agent fallback transcripts (Squawk `b2557d18`, Squeal `db598f09`) so manual runs follow Squeal's remote pools and never collide with Squeal's daemon.
- 2026-12-06, the human + Opus 5.5 verification (`222a24ea` on `main` `d54cd955a2`):
  - **Command shape:** `squeal exec -- <cmd>` follows the configured `pools.json` stack with zero placement flags; `squeal hold -- <cmd>` stays local-only (sharing the hold + permit core). `bypass` rejected.
  - **Remote tree:** reuse the leased machine and synced tree; mark `dirty: true` in `owner.json` before running so `tree-owner.ts`'s `sweep()` cleans leftovers both on exit and after crashes, keeping `installed.json` and keeping `holds()` valid.
  - **Local limit:** draw 1 permit from the existing host `LockFilePool` (`~/.config/squeal/config.json` `capacity`) with a separate mark file and an initial unmeasured core assumption for bursts; do not claim `pools.json` `local.maxLeases`. Surface held commands and external permits in `squeal ps`.
  - **Daemon lifecycle:** remote exec requires a live daemon via new `exec-begin`/`exec-end` socket requests (busy-lane guard preventing idle sleep and lease release). Dropping direct CLI-to-remote bypass around a dead or stuck daemon: follows `whenLost` (`local` with permits, or refuse under `whenLost: "not-run"` pointing to `squeal hold`).
  - **Hooks:** keep `exec` and `hold` exempt from `005 D8` (`denyWhenCurrent`), and count wrapped test runs in `005 D7` adoption telemetry.
  - **Spec home:** new Spec 030, amending `011 C9`/`C10`, `026 D15.4`/`D16.4`, `014`, and `005 D7`/`D8`.
- 2026-12-07, alignment with task `d3f0cb7a` (Waves A/B: `011-496`, `018-83`, `017-42`, `018-84`, `018-85`, `021-46`, `#365`):
  - Remote `squeal exec` takes zero local `PermitPool` permits (matching `021-46`); static multi-worktree SSH hosts documented as not isolating sibling worktrees' `admitRun()` tiers.
  - Default agent `squeal status` stays minimal (`holds` entry only, matching `018-84` / `#365`); process and permit details live in `squeal ps`.
  - Keep `hold.ts` exit `125` on store write lock (`BUSY_BOUND_MS`) now that `017-42` + `018-85` prune the SQLite stores.
  - Drafted `spec.md` (D1 to D9) on `origin/main` `ae094d1ba1` (`0.1.772`) for human review; Wave 1 starts after `d3f0cb7a` Wave B lands on `main`.
- 2026-12-07, the human (task `9930844b`): settled all three open questions:
  - Share `capacity.hostSlots` only in v1 (no `capacity.execSlots` config knob).
  - Keep `120 s` bounded permit wait and `Math.max(1, Math.floor(hostSlots / 2))` initial assumed cores as built-in behavior, with no `--permit-wait` or `--cores` CLI flags.
  - Confirmed `squeal start` preserves a live remote `exec` hold until `exec-end` or `holderGone`.
- 2026-12-07, the human (task `282d7e4d`): invoked `/coordinator Spec 030` after `d3f0cb7a` Wave B (`0.1.774`) landed on `main`. Stage moved to `approved`, board created (`docs/board/active/030-manual-exec.md`), and Wave 1 (`030-01`, `030-02`) briefed.
- 2026-12-07, coordinator `282d7e4d`: Wave 1 (`030-01`, `030-02`) landed on `main` in `0.1.775` after repair of review `0.1.775` B1/B2 (`9111b25594`), `reviews/0.1.775-r2.md` PASS, and green candidate CI `47834821047`.
- 2026-12-07, coordinator `d3f0cb7a`: Wave 1 (`030-01`, `030-02`) released in `0.1.776` (`squeal--v0.1.776` and `v0.1.776` at `e38fe4d85c`, `v0` moved, hub `bea6fa6`, GitHub latest with `install.sh` and both Codex runtime assets sha256 `ffb0b44c…`; exact-commit full-suite CI `47846564307` and Private material `47846564385` green).
- 2026-12-07, coordinator `282d7e4d` (Wave 2 amendment to D3): `exec-begin`/`exec-end` use the daemon's non-blocking `remembered(...)` + `exec-begin-status`/`exec-end-status` wire shape (`{ requestId, settled, outcome, error }`, matching `hold` and `remote-sleep`) so the socket handler stays within its 100 ms memory-only budget.
- 2026-12-07, coordinator `282d7e4d`: Wave 2 (`030-03`, `030-04`) landed on `main` in `0.1.777` after repairing reviews `0.1.777` (B1/B2/S1/S2) and `0.1.777-r2` (B3), `reviews/0.1.777-r3.md` PASS, and green candidate CI `47853501320`.
- 2026-12-07, coordinator `282d7e4d`: Wave 3 (`030-05`, `030-06`) landed on `main` in `0.1.778` after repairing reviews `0.1.778` (B1/B2 + remote-hold status guidance) and CI `47863543281` (`worktree-meta` JSDoc literal + quoted-basename regex), `reviews/0.1.778-r3.md` PASS, and green candidate CI `47866487899`.
- 2026-12-07, coordinator `282d7e4d`: Wave 4 (`030-07`) landed on `main` in `0.1.779` after loopback `sshd` E2E + live dogfooding (`lessons.md`, fixing same-worktree `tmp/coverage/` sweep in `tree-owner.ts`), `reviews/0.1.779.md` PASS, and green candidate CI `47875205354`. All 7 rows (`030-01`..`030-07`) archived; Stage moved to `shipped`.
- 2026-12-07, coordinator `282d7e4d`: post-ship quality scan landed (`reviews/quality-030.md`, 0 drop candidates, 9 proposed follow-up rows, 10 small slices), and `0.1.779` released through the hub (`squeal--v0.1.779`, `v0.1.779`, `v0` at `63519e5a4e`, hub `da6bc2f`, GitHub latest with `install.sh` and Codex runtime assets sha256 `456aa17b…`; exact-commit main CI `47878348324` and Private material `47878348194` green; release window free).

## Open questions

None.

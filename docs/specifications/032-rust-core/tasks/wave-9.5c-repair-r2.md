# Spec 032, Wave 9.5c R2 Single-Owner Repair (`R2-B1`, `R2-B2`)

Human-approved repair brief (`askSeq: 4427`, 2026-12-15) for [Wave 9.5c R2 review](../reviews/wave-9.5c-r2.md) (`FAIL b2c7d28344822ce4e40720ef2a28e85afe817ca1`). `B2`, `B4`, `B5`, and `B6` are closed (including real `macos-26` CI green with `security-framework 3.7.0`). Only two registry-boundary blockers remain, owned cleanly by one worker.

## Guardrails

- Zero TypeScript `src/` or `plugins/` edits; zero live user store or `~/.squeal` writes.
- Keep `unsafe_code = "deny"`, files `<= ~300` lines, 1 consolidated integration test binary (`rust/crates/squeal-remote/tests/remote.rs`), Spec 029 D1 boundary tests (`boundaries.rs`) green, and zero forbidden TLS deps in `cargo tree`.
- Avoid Linux `ETXTBSY` in any fake shell scripts (write via child `/bin/sh -c 'cat > "$1" && chmod 755 "$1"'`).
- Reproduce BOTH `R2-B1` and `R2-B2` red BEFORE fixing them; commit cleanly (one commit per blocker).

## Blockers to Fix

### R2-B1 (`032-300`): Refused ownership edit erases live registry on read error
- **Locations:** `rust/crates/squeal-remote/src/registry/store.rs`, `rust/crates/squeal-remote/src/machine_share/loss.rs`, `rust/crates/squeal-remote/src/machine_share/acquire.rs`.
- **Root cause:** `edit_owned` calls `Registry::change`, which ignores `read.problem` (e.g. `EACCES` on the registry file while the parent directory is writable) and unconditionally renames an empty/new file over the existing valid registry even when the closure returns `false` (refusal).
- **Single-owner fix:**
  - Add a checked locked transaction method on `Registry` (e.g. `try_change<R>(&self, edit: impl FnOnce(&mut Vec<MachineRecord>) -> (bool, R)) -> io::Result<R>`) that:
    1. Acquires the existing registry lock.
    2. Distinguishes an absent registry file (`NotFound` -> empty `Vec`) from an unreadable or corrupt/problematic file (`read.problem` / `Err` -> immediately return `Err` WITHOUT writing or renaming anything!).
    3. Runs the closure; if the closure returns `(false, value)` (refusal / no-op), immediately return `Ok(value)` WITHOUT writing or renaming anything!
    4. Only writes + atomically renames when the read succeeded AND the closure returned `(true, value)`.
  - Keep legacy `record` / corrupt-file recovery separate where explicitly required by `registry-compat`.
  - Use `try_change` in `edit_owned` and in `machine_share` ownership-sensitive publication/wake/exit checks so a read failure or refusal NEVER modifies or overwrites the registry file.
  - **Regression tests:** reproduce both claimed-wake and retained-wake foreign handoffs where the valid registry file is made unreadable (`000` on non-root, plus an injected read-error unit/integration path if running as root) before wake resumes, then restored to `0600`; assert reach fails, original registry bytes are byte-for-byte unchanged, and the successor's lease survives both reach and subsequent `release()`.

### R2-B2 (`032-297`/`032-300`): Failed fresh publication allows unleased use and orphans cleanup on exit
- **Locations:** `rust/crates/squeal-remote/src/machine_share/{acquire,owner,exit,loss}.rs`.
- **Root cause:** `acquire.rs:131-156` only rejects `Ok(false)` (duplicate ID); on `Err` from registry publication (e.g., transient `0500` dir `EACCES`), `track(Err)` logs and proceeds to call `hold` + publish the machine as awake with no confirmed lease (even when another worktree `b` concurrently registered that ID). And if `begin_exit` arrived while fresh acquire was draining and publication hit `EACCES`, `exit.rs:50-55` mistakes the unrecorded fresh allocation for a lost lease and drops it without releasing even after registry access recovers.
- **Single-owner fix:**
  - Require a committed positive ownership confirmation from `try_change` BEFORE calling `self.lease.hold(&id)` or publishing the machine as awake/usable! Never expose a shared ID on `Err` or `Ok(false)`.
  - Track a **pending unrecorded fresh allocation** separately from a machine that was recorded and later lost its lease (`Ownership::PendingFresh` vs `Ownership::Confirmed` vs lost).
  - When fresh publication fails with an I/O error:
    - Do NOT publish as awake or hold the lease.
    - If `begin_exit` is NOT active (normal reach failure): attempt a bounded reconciliation under the lock (e.g. retry publish / record-or-detect-collision within a small bounded retry window; if confirmed unused & recorded or confirmed unrecorded-and-non-colliding, run release cleanly once or retain pending handle for exit; on collision with another owner NEVER release the successor's machine!). Return an explicit error naming the machine ID if cleanup/ownership remains unresolved.
    - If `begin_exit` IS active (or later runs `release()` while a pending fresh allocation exists): reconcile under the lock within a bounded budget WITHOUT rerunning provisioning; if registry access recovered and the ID does not collide with another owner, record (or confirm absence of foreign owner) and run normal `daemon-exit` release exactly once; if another owner owns that ID (collision), NEVER release their machine; if registry stays unreadable past the budget, log/surface an explicit unresolved-cleanup diagnostic naming the machine ID instead of silently discarding it.
  - **Regression tests:** reproduce EVERY case from `reviews/wave-9.5c-r2.md:75-81`:
    1. Concurrent `b` holds `cmd:box` + transient `EACCES` on `a` publication -> `a` fails reach (NEVER `Ok`, `awake == false`), `b`'s lease untouched, `b` NEVER released.
    2. No `b` + transient `EACCES` on `a` publication -> `a` does NOT expose awake unleased machine.
    3. `exit` during fresh acquire + transient `0500` `EACCES` on publication restored to `0700` before exit finishes -> reach refused, `a:daemon-exit` runs once, detached row recorded.
    4. Unrecoverable registry error during exit -> explicit unresolved diagnostic naming the machine ID (not silent drop).

## Verification

1. `~/.cargo/bin/cargo fmt --check`
2. `~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-remote --all-targets -- -D warnings`
3. `~/.cargo/bin/cargo tree --locked -p squeal-remote` (host + musl + darwin) — 0 forbidden TLS matches
4. `~/.cargo/bin/cargo test --locked -j 2 -p squeal-remote --test remote` on all 4 Linux cells (Node 26.13 / 22.19 × real / symlinked `TMPDIR`)
5. `git diff --check`, zero TS `src/` or `plugins/` edits, `squeal status --wait 60000 <changed-paths>`.

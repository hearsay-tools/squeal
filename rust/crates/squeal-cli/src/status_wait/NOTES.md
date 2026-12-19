# Named status, waits and warmup (032-338)

`status.rs` still owns pathless snapshots and timing. `status_wait::live` pins
one clone incarnation and registration. A read never launches or registers one.
An initial `Refresh` reconciles edits; `Status` observes subsequent work. The
checkpoint before and after the status read, the revision and the store's state
marker guard against a verdict across publications. `selection` uses exact
project/path pairs, and `walks` reads the frozen closures and compressed walks
when the daemon cannot name a source's readers unambiguously. A stopped store
can show old results, not give a passing verdict. JSON selection aliases are
kept: `named` for a snapshot, `wait` for a wait.

## D15 differences and bounds

- The clone protocol has no per-check request. As agreed with the wave
  coordinator, `--check` on a named file uses `Run` for a missing whole-file
  result on a wait. A snapshot never queues it. `focus` projects literal text
  matches and file-load failures from stored checks at the current key. This
  is `source: "stored"` (or null), **not** a focused run. It gives exit 1 for
  a matching failure and 3 otherwise. In particular TypeScript's node:test
  fallback can instead return a whole-file verdict for an unrelated failure.
- The clone does not publish the TypeScript daemon's rekey-move window. The
  edit wait uses the all-work fallback (news from changes in current failures,
  quiet when nothing is pending), not a guessed `wait.edit`. The legacy daemon
  row is also absent. The pinned checkpoint supplies the heartbeat for these
  commands, so its status omits the synthetic no-daemon standing. Plain
  pathless status is unchanged. Checkpoint history and revision provenance can
  differ from the TypeScript daemon's even on identical files.
- The named wait handles core file verdicts. The specialized TypeScript
  promotion, paused group, per-path lint, remote outage and pending discovery
  explanations are not reproduced here. A wait sends at most one `Run` for
  up to 1024 directly named files. The socket deadline bounds daemon requests,
  not SQLite's busy retry or the cost of the final read and formatting.
- `warmup::dispatch_warmup_files` requests a waiting checkpoint of the full
  inventory, including slow files. At this baseline that queues missing results,
  not a forced rerun of current files, even for setup. This is the single
  integration point for 032-339's forced-files request. No observing checkpoint
  ID is available, so slow files and candidates are explicitly unobserved, never
  reported clean from an earlier ignored-read record. The summary uses current
  keys and does not update cache usage. Setup without installed Vitest/Jest
  dependencies reports a skip, not a validation verdict. `--no-warmup` never
  enters this code.

# toolchain-and-platform probes (throwaway)

Spec 032 research, `../../toolchain-and-platform.md`. Not part of any build; delete freely.

- `detach.sh` (Q4): which detached child survives a stop of the systemd user unit that started it. Needs a systemd user manager; starts and stops only its own transient units.
- `alloc-probe/` (Q3): idle RSS per global allocator. `run.sh` builds with `-j 2` under `nice` into `$TMPDIR`.
- `json-probe/` (Q6): where `serde_json` output differs from `JSON.stringify`.

No `target/` or `Cargo.lock` is kept here.

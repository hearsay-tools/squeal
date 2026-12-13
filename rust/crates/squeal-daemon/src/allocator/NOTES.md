# Daemon allocator (032-58)

**69:** put `squeal_daemon::install_daemon_allocator!();` at module scope
in the development binary only. Give its `[[bin]]` entry `required-features
= ["daemon-allocator"]`. **70/71:** build/test with `--features daemon-allocator`.
Without that feature, focused library builds skip jemalloc's C build. With
it, linking the library alone does not install a global allocator or export
its configuration. No CLI setting, inherited environment or Cargo-wide
`RUSTFLAGS` needed.

The macro uses the locked prefixed jemalloc startup symbol: 1,000 ms dirty
page decay on both targets and Linux background threads. At startup check
`allocator::controls()` for actual settings (Linux reads `background_thread`;
Apple has no such support). Environment overrides can defeat the defaults.
After idle writer checkpoints and `shrink_memory`, call `allocator::purge()`
once, not per engine or on the polling path. It is synchronous, returns an
I/O error for a failed mallctl, and does not guarantee an RSS drop. It uses
`tikv-jemalloc-sys` because the purge command takes no input or output. The
ordinary controls use `tikv-jemalloc-ctl`.

Probe from `rust/`:

```sh
~/.cargo/bin/cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --test allocator -- --nocapture
```

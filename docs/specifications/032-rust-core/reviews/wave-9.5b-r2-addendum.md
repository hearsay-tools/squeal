# PASS (D15 addendum) 01f7e27a843dacc10ea6e83c9aa7ccdc43857ded

Human decision (`askSeq: 2957`, 2026-12-15) on [Wave 9.5b R2](wave-9.5b-r2.md):

- **Accepted under Spec 032 D15:** keep `Disk::list` (`rust/crates/squeal-remote/src/blob_cache/installed.rs`) skipping undecodable non-UTF-8 directory entries rather than emulating Node.js's lossy `readdirSync(..., 'utf8')` `U+FFFD` aliasing and double-hashing quirk (synthetic non-UTF-8 bytes inside `node_modules/` or `patches/` aliasing onto literal `U+FFFD` siblings).
- **Test nit `N1`:** `tests/remote/connect/force.rs` (`beforeForce: true` opt-in in the fake-peer test) may be folded into Slice 9.5d in passing; it does not block Slice 9.5b.
- **Unchanged code:** `01f7e27a843dacc10ea6e83c9aa7ccdc43857ded` is unchanged. All other R1 findings (`B2` macOS APFS `EILSEQ`, `B3` SSH exit-255 drain/loss/crashed report, `B4` UTF-16 `PruneError`/callbacks, `B5` D14/D15 canonical sorted log traversal, `S1` run-keyed `beforeForce` completion) were closed and verified in [wave-9.5b-r2.md](wave-9.5b-r2.md), with all three candidate CI workflows (`Rust` `49543168418` including `macos-26`, `Rust parity` `49543168171`, `Private material` `49543168693`) green on attempt 1.
- **Standing D15 review calibration for Slices 9.5c and 9.5d:** strictly block on real protocol, TLS/CA/fingerprint/proxy, SSH/tunnel, lock/lease/registry format, CLI/machine-output, provenance, safety, and real cross-platform bugs; document benign D15 divergences instead of blocking over synthetic JS/Node-internal fuzz quirks that do not occur in real repositories or packages.
- **Original record:** [wave-9.5b-r2.md](wave-9.5b-r2.md) remains on record unchanged.

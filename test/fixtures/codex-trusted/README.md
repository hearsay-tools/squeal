# What Codex users have approved

Codex trusts a hook by its exact command and, for a plugin's hooks, by a hash of every file in the plugin's folder. After any change it skips the hooks without a word until the user approves them again (032-949).

Any commit in the marketplace makes Codex put the shipped files back (032-987). So where the plugin's adapter can hand over by itself, both installers leave its folder as shipped and write only `dist/runtime.mjs` of the runtimes in Codex's data folder (`codexRuntime` in `install.sh`, `rust/crates/squeal-cli/src/update/codex.rs`). Codex does not hash that folder: a change there costs no approval. A plugin whose hooks never ran has no runtime there yet: the installers publish its seed first, as its adapter would. The files below are for a plugin without a usable seed or runtime.

These are the files that `install.sh` and `squeal update` write there, byte for byte, with `<native>` for the native installation's folder and `<event>` for the hook. The tests of both installers read them from here.

**A change of these files makes each of those users approve all ten hooks again.** When that is wanted, change it here, in `install.sh` (`codexForwarder`, `codexLauncher`, `hooks`) and in `rust/crates/squeal-cli/src/update/` (`harness.rs`, `install.rs`), and say so in the release notes.

- `forwarder.mjs`: the plugin's ten `dist/<event>.mjs`.
- `squeal-launcher`: the plugin's `bin/squeal-launcher`.
- `hooks.json`: Codex's own `hooks.json`, where the plugin is not installed.

mod checks;
mod ci;
mod code_gate;
mod daemon;
mod hold_exec;
mod impact;
mod lifecycle;
mod proof;
mod ps;
mod remote;
mod run;
mod setup;
mod status_at;
mod status_wait;
mod store_commands;
mod transfer;
mod update;
mod version;

// 032-346 and 032-1134: the native update and status --wait entries are the
// only differences. Use the same exact literals as the CLI parity contract.
fn native_help(ts: &str) -> String {
    fn stanza(name: &str) -> &'static str {
        include_str!("../../../../test/contracts/cli/cli.parity.test.ts")
            .split_once(&format!("const {name} = `"))
            .unwrap()
            .1
            .split_once('`')
            .unwrap()
            .0
    }
    ts.replace(
        "  squeal update                 Update the plugin in every harness that has it, to one
                                version, the fixed Codex plugin's runtime, and the
                                launcher install.sh put on the PATH\n",
        stanza("NATIVE_UPDATE_HELP"),
    )
    .replace(stanza("TYPESCRIPT_WAIT_HELP"), stanza("NATIVE_WAIT_HELP"))
}

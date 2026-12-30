use super::*;
use std::os::unix::fs::symlink;

#[test]
fn switches_installed_wrappers_then_restores_original_bytes() {
    let tmp = temp();
    let home = tmp.path();
    let binary = home.join("squeal");
    fs::write(&binary, fixture::script("0.2.0", "echo native \"$@\"")).unwrap();
    pack(home, &binary, "0.2.0");
    let claude = home.join("claude/plugins/cache/hearsay/squeal/0.1.1");
    let codex = home.join("codex/plugins/cache/hearsay/squeal/1.0.4");
    let data = home.join("data/squeal");
    let agy = home.join(".gemini/antigravity-cli/plugin_data/squeal/bin/squeal");
    let pi = home.join(".pi/agent/settings.json");
    let open = home.join(".config/opencode/opencode.json");
    fs::write(home.join("bin/squeal"), "# squeal-launcher format 10\n").unwrap();
    let opencode = format!(
        r#"{{"plugin":["other","file:{}/opencode/0.1.1"]}}"#,
        data.display()
    );
    let originals = [
        (
            claude.join("bin/squeal-launcher"),
            include_str!("../../../../../plugins/claude-code/bin/squeal-launcher"),
        ),
        (claude.join("hooks/run"), "ts run"),
        (codex.join("dist/stop.mjs"), "ts stop"),
        (codex.join("bin/squeal-launcher"), launchers::SPLIT),
        (
            home.join("codex/plugins/data/squeal-hearsay/bin/squeal"),
            launchers::SPLIT,
        ),
        (
            pi.clone(),
            r#"{"packages":["../../data/squeal/pi/0.1.1","./other"]}"#,
        ),
        (open.clone(), opencode.as_str()),
        (agy.clone(), "# squeal-launcher format 8\n"),
    ];
    for (path, text) in &originals {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    for h in ["pi", "opencode"] {
        fs::create_dir_all(data.join(h).join("0.1.1")).unwrap();
    }
    symlink("0.1.1", data.join("opencode/current")).unwrap();
    let update = || ok(isolated(home, BIN).args(["update", "--yes"]));
    update();
    assert_eq!(
        ok(isolated(home, &originals[0].0).env("PATH", "")),
        "native\n"
    );
    assert_eq!(
        ok(isolated(home, &originals[1].0).args(["node", "./dist/stop.mjs"])),
        "native hook claude-code stop\n"
    );
    assert_eq!(
        ok(isolated(home, "node").arg(&originals[2].0)),
        "native hook codex stop\n"
    );
    assert_eq!(ok(&mut isolated(home, &originals[4].0)), "native\n");
    assert_eq!(ok(&mut isolated(home, agy)), "native\n");
    // Codex skips the hooks after any change here; see the fixture's README.
    let native = home.join("native").display().to_string();
    for (path, trusted) in [
        (
            &originals[2].0,
            include_str!("../../../../../test/fixtures/codex-trusted/forwarder.mjs"),
        ),
        (
            &originals[3].0,
            include_str!("../../../../../test/fixtures/codex-trusted/squeal-launcher"),
        ),
    ] {
        let trusted = trusted
            .replace("<native>", &native)
            .replace("<event>", "stop");
        assert_eq!(fs::read_to_string(path).unwrap(), trusted);
    }
    for h in ["pi", "opencode"] {
        let dir = data.join(h).join("current");
        assert_eq!(dir.read_link().unwrap(), Path::new("0.2.0"));
        assert!(dir.join("package.json").is_file());
        for path in ["client/socket.mjs", &format!("{h}/index.mjs")] {
            let rel = Path::new("shims").join(path);
            assert_eq!(
                fs::read(dir.join(&rel)).unwrap(),
                fs::read(home.join("native/current").join(&rel)).unwrap()
            );
        }
    }
    assert!(fs::read_to_string(pi).unwrap().contains("pi/current"));
    let text = fs::read_to_string(&open).unwrap();
    assert!(text.contains("opencode/current") && text.contains("other"));
    update();
    assert_eq!(fs::read_to_string(&open).unwrap(), text);
    ok(isolated(home, BIN).args(["update", "--yes", "--rollback"]));
    for (path, text) in originals {
        assert_eq!(fs::read_to_string(path).unwrap(), text);
    }
    assert_eq!(
        data.join("opencode/current").read_link().unwrap(),
        Path::new("0.1.1")
    );
}

/// The guard in Antigravity's runner reads the input to find the workspace.
#[test]
fn antigravity_hooks_get_their_input_after_the_switch() {
    let shipped = include_str!("../../../../../plugins/antigravity/hooks/run");
    let (guard, _) = shipped.split_once("# Spec 025 D7:").unwrap();
    // As an earlier switch left it, too: the next one repairs it.
    let silent = format!("{guard}# Native hook\nexit 0\n");
    for original in [shipped, &silent] {
        let tmp = temp();
        let home = tmp.path();
        let binary = home.join("squeal");
        fs::write(&binary, fixture::script("0.2.0", "echo native \"$@\"; cat")).unwrap();
        pack(home, &binary, "0.2.0");
        fs::write(home.join("bin/squeal"), "# squeal-launcher format 10\n").unwrap();
        let plugin = home.join(".gemini/config/plugins/squeal");
        let run = plugin.join("hooks/run");
        fs::create_dir_all(run.parent().unwrap()).unwrap();
        fs::write(&run, original).unwrap();
        ok(isolated(home, BIN).args(["update", "--yes"]));
        let input = home.join("input.json");
        let text = "{\"toolCall\":\"caf\u{e9} %s \\n\"}\n\n";
        fs::write(&input, text).unwrap();
        for event in ["session-start", "pre-invocation", "pre-tool-use", "stop"] {
            let mut cmd = isolated(home, "sh");
            cmd.current_dir(&plugin).arg("./hooks/run");
            if event != "session-start" {
                cmd.arg("--if-squeal");
            }
            cmd.args(["node", "--disable-warning=ExperimentalWarning"])
                .arg(format!("./dist/{event}.mjs"))
                .stdin(fs::File::open(&input).unwrap());
            assert_eq!(
                ok(&mut cmd),
                format!("native hook antigravity {event}\n{text}")
            );
        }
        ok(isolated(home, BIN).args(["update", "--yes", "--rollback"]));
        assert_eq!(fs::read_to_string(&run).unwrap(), original);
    }
}

#[test]
fn antigravity_session_uses_the_updated_data_launcher_until_rollback() {
    if !has_packer() {
        return;
    }
    let tmp = temp();
    let home = tmp.path();
    let repo = live::Repo::new(home, "repo");
    let data = home.join(".gemini/antigravity-cli/plugin_data/squeal");
    let launcher = data.join("bin/squeal");
    let versioned = data.join("versions/0.1.812/bin/squeal");
    let original = fs::read(root().join("plugins/codex/bin/squeal-launcher")).unwrap();
    let paths = [home.join("bin/squeal"), launcher.clone(), versioned];
    for path in &paths {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, &original).unwrap();
    }
    pack(home, Path::new(BIN), env!("SQUEAL_VERSION"));
    ok(isolated(home, BIN)
        .args(["update", "--yes"])
        .args(channel::opt_in()));
    let input = home.join("start.json");
    fs::write(
        &input,
        squeal_json::to_string(&squeal_json::object! {
            "conversationId"=>"agy-1", "hookEventName"=>"SessionStart",
            "cwd"=>home.join("repo").to_str().unwrap()
        }),
    )
    .unwrap();
    let output = ok(repo
        .cmd(home.join("bin/squeal"))
        .args(["hook", "antigravity", "session-start"])
        .env("ANTIGRAVITY_CONVERSATION_ID", "agy-1")
        .env("PLUGIN_DATA", &data)
        .stdin(fs::File::open(input).unwrap()));
    let hook = squeal_json::parse(&output).unwrap();
    let text = hook["injectSteps"][0]["systemMessage"]["systemMessage"]
        .as_str()
        .unwrap();
    let cmd = text
        .split('`')
        .skip(1)
        .step_by(2)
        .find_map(|s| s.split_once(' ').map(|(command, _)| command))
        .unwrap_or_else(|| panic!("no command in {text}"));
    assert_eq!(Path::new(cmd), launcher, "{text}");
    for path in &paths {
        assert!(
            fs::read_to_string(path)
                .unwrap()
                .contains("# squeal-launcher format 11"),
            "{path:?}"
        );
    }
    assert_eq!(
        ok(repo.cmd(cmd).arg("--version")).trim(),
        env!("SQUEAL_VERSION")
    );
    ok(isolated(home, BIN).args(["update", "--rollback", "--yes"]));
    for path in paths {
        assert_eq!(fs::read(path).unwrap(), original);
    }
}

#[test]
fn bind_outside_opted_in_repos_is_silent() {
    let tmp = temp();
    let home = tmp.path();
    ok(isolated(home, "git").args(["init", "-q"]));
    for h in ["pi", "opencode"] {
        let output = isolated(home, BIN)
            .args(["hook", "bind", h])
            .output()
            .unwrap();
        assert!(
            output.status.success() && output.stderr.is_empty(),
            "{output:?}"
        );
        assert_eq!(output.stdout, b"null\n");
    }
    assert!(!home.join(".git/squeal").exists());
}

#[test]
fn installed_entries_deliver_live_pi_and_opencode_messages() {
    if !has_packer() {
        return;
    }
    let tmp = temp();
    let home = tmp.path();
    let repo = live::Repo::new(home, "live repo");
    for harness in ["pi", "opencode"] {
        fs::create_dir_all(home.join("data/squeal").join(harness)).unwrap();
    }
    pack(home, Path::new(BIN), env!("SQUEAL_VERSION"));
    ok(isolated(home, BIN)
        .args(["update", "--yes"])
        .args(channel::opt_in()));
    ok(repo.cmd("node").args([
        "--input-type=module",
        "-e",
        r#"
import assert from 'node:assert/strict';
import { readFileSync, statSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
const cwd = process.cwd();
async function load(harness) {
  const dir = `${process.env.XDG_DATA_HOME}/squeal/${harness}/current`;
  const pkg = JSON.parse(readFileSync(`${dir}/package.json`, 'utf8'));
  const entry = harness === 'pi' ? pkg.pi.extensions[0] : pkg.exports['./server'];
  assert.equal(entry, './entry.mjs');
  assert.equal(pkg.main, entry);
  assert.equal(statSync(`${dir}/${entry}`).mode & 0o777, 0o644);
  return (await import(pathToFileURL(`${dir}/${entry}`))).default;
}
const pi = await load('pi');
const handlers = {}, messages = [];
pi({ on: (n, f) => handlers[n] = f, sendMessage: m => messages.push(m) });
const ctx = { cwd, mode: 'rpc', sessionManager: { getSessionId: () => 'pi-live-1' } };
await handlers.session_start({reason: 'startup'}, ctx);
assert.equal(messages[0]?.customType, 'squeal');
assert.match(messages[0].content, /SQUEAL/i);
await handlers.session_shutdown({reason: 'quit'}, ctx);
const plugin = await load('opencode');
assert.equal(plugin.id, 'squeal');
const client = { session: { get: async ({path: {id}}) => ({data: {id}}) } };
const server = directory => plugin.server({directory, worktree: directory, client});
assert.deepEqual(await server(process.env.HOME), {});
const hooks = await server(cwd);
const sessionID = 'oc-live-1';
const parts = [];
await hooks['chat.message']({sessionID}, {message: {id: 'msg_1', sessionID}, parts});
assert.equal(parts[0]?.synthetic, true);
assert.equal(parts[0].type, 'text');
assert.match(parts[0].text, /SQUEAL/i);
await hooks.dispose();
"#,
    ]));
}

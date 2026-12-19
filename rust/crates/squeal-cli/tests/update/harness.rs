use super::*;
use std::os::unix::fs::symlink;

#[test]
fn switches_installed_wrappers_then_restores_original_bytes() {
    let tmp = temp();
    let home = tmp.path();
    let binary = home.join("squeal");
    fs::write(&binary, "#!/bin/sh\necho native \"$@\"\n").unwrap();
    pack(home, &binary, "0.2.0");
    let claude = home.join("claude/plugins/cache/hearsay/squeal/0.1.1");
    let codex = home.join("codex/plugins/cache/hearsay/squeal/1.0.4");
    let data = home.join("data/squeal");
    let pi = home.join(".pi/agent/settings.json");
    let open = home.join(".config/opencode/opencode.json");
    fs::write(home.join("bin/squeal"), "old").unwrap();
    let originals = [
        (claude.join("bin/squeal-launcher"), "ts launcher"),
        (claude.join("hooks/run"), "ts run"),
        (codex.join("dist/stop.mjs"), "ts stop"),
        (
            home.join("codex/plugins/data/squeal-hearsay/bin/squeal"),
            "ts bin",
        ),
        (
            pi.clone(),
            r#"{"packages":["../../data/squeal/pi/0.1.1","./other"]}"#,
        ),
        (open.clone(), r#"{"plugin":["other"]}"#),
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
    assert_eq!(ok(&mut isolated(home, &originals[3].0)), "native\n");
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

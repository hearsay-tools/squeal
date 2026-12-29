//! 032-1152: edits inside the registration, not just elsewhere in the file.
use super::*;

#[test]
fn edited_package_options_survive_switches_and_rollback() {
    for (shell, last) in [(true, false), (true, true), (false, true), (false, false)] {
        let tmp = machine();
        let h = tmp.path();
        let old = format!("file:{}/data/squeal/opencode/old", h.display());
        write(
            h,
            OC,
            &to_string(&squeal_json::object! {"plugin"=>vec![old.clone()]}),
        );
        install(h, false);
        let current = format!("file:{}/data/squeal/opencode/current", h.display());
        let edit = |version: &str, n: i64| {
            let pi = format!("{}/data/squeal/pi/{version}", h.display());
            write(
                h,
                PI,
                &to_string(
                    &squeal_json::object! {"packages"=>squeal_json::array![squeal_json::object!{"source"=>pi,"mine"=>n}]},
                ),
            );
            write(
                h,
                OC,
                &to_string(
                    &squeal_json::object! {"plugin"=>squeal_json::array![squeal_json::array![current.clone(),squeal_json::object!{"mine"=>n}]]},
                ),
            );
        };
        let read = |p: &str| parse(&fs::read_to_string(h.join(p)).unwrap()).unwrap();
        edit("current", 5);
        fixture::release(h, "0.2.0-beta.105");
        switch(h, shell, "0.2.0-beta.105");
        let pi = read(PI);
        let name = if shell { "0.2.0-beta.105" } else { "current" };
        assert_eq!(pi["packages"][0]["mine"], 5, "{pi:?}");
        assert!(
            pi["packages"][0]["source"]
                .as_str()
                .unwrap()
                .ends_with(name)
        );
        assert_eq!(read(OC)["plugin"][0][1]["mine"], 5);
        edit(name, 6);
        ok(cmd(h, last).args(["--rollback", "--yes"]));
        let pi = read(PI);
        assert_eq!(pi["packages"].as_array().unwrap().len(), 1);
        assert_eq!(pi["packages"][0]["source"], "../../data/squeal/pi/old");
        assert_eq!(pi["packages"][0]["mine"], 6);
        let oc = read(OC);
        assert_eq!(oc["plugin"][0][0], old.as_str());
        assert_eq!(oc["plugin"][0][1]["mine"], 6);
    }
}

#[test]
fn one_removed_hook_stays_removed_while_the_other_updates() {
    let tmp = machine();
    let h = tmp.path();
    let path = "claude/settings.json";
    install(h, true);
    let read = || parse(&fs::read_to_string(h.join(path)).unwrap()).unwrap();
    let doc = read();
    let first = doc["hooks"]["SessionStart"][0].clone();
    assert_eq!(doc["hooks"]["SessionStart"].as_array().unwrap().len(), 2);
    let mine = squeal_json::object! {"matcher"=>"mine"};
    let edited = squeal_json::object! {"hooks"=>squeal_json::object! {"SessionStart"=>vec![mine.clone(),first.clone()]}};
    write(h, path, &to_string(&edited));
    install(h, true);
    assert_eq!(read(), edited);
    ok(cmd(h, false).args(["--rollback", "--yes"]));
    assert_eq!(read()["hooks"]["SessionStart"], squeal_json::array![mine]);
}

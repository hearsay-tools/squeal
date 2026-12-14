use super::{tree, venv, write};
use squeal_hosts::pytest::{Project, environment::read_environment};
use std::fs;

#[test]
fn code_free_build_stage_requires_record_and_rechecks_outside_code() {
    let (_dir, w) = tree();
    let stage = tempfile::tempdir_in("/tmp").unwrap();
    let pkgs = stage.path().canonicalize().unwrap().join("pkgs");
    write(&pkgs, "pyproject.toml", "[project]");
    write(&pkgs, ".venv/lib/ignored.py", "");
    venv(w.root());
    let site = w.root().join(".venv/lib/python3.13/site-packages");
    let dist = site.join("app-1.dist-info");
    write(
        &dist,
        "direct_url.json",
        &format!(
            r#"{{"url":"file://{}","dir_info":{{"editable":true}}}}"#,
            pkgs.display()
        ),
    );
    write(&site, "app.pth", &format!("{}\n", pkgs.display()));
    let p = Project::default();
    assert!(read_environment(&w, &p).is_err());
    write(
        &dist,
        "RECORD",
        "\"app.pth\",sha256=x,6\napp-1.dist-info/RECORD,,\n",
    );
    let env = read_environment(&w, &p).unwrap();
    assert!(env.is_current().unwrap());
    write(&pkgs, "src/app.py", "");
    assert!(!env.is_current().unwrap());
    assert!(read_environment(&w, &p).is_err());
    fs::remove_file(pkgs.join("src/app.py")).unwrap();
    write(
        &site,
        "app.pth",
        "import sys; sys.path.insert(0, '/elsewhere')",
    );
    assert!(read_environment(&w, &p).is_err());
    let name = "__editable___app_finder";
    write(
        &site,
        "app.pth",
        &format!("import {name}; {name}.install()"),
    );
    let finder = format!("{name}.py");
    write(
        &site,
        &finder,
        "MAPPING: dict[str, str] = {}\nNAMESPACES = {}",
    );
    let env = read_environment(&w, &p).unwrap();
    write(&site, &finder, "MAPPING = {'x': 'y'}\nNAMESPACES = {}");
    assert!(!env.is_current().unwrap());
    write(&dist, "RECORD", "app-1.dist-info/RECORD,,\n");
    fs::remove_file(site.join("app.pth")).unwrap();
    let env = read_environment(&w, &p).unwrap();
    write(stage.path(), ".git", "gitdir: sibling");
    assert!(!env.is_current().unwrap());
    assert!(read_environment(&w, &p).is_err());
}

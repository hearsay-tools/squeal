use super::{tree, venv, write};
use squeal_hosts::pytest::{Project, enumerate::list_test_files, environment::*};
use std::fs;

#[test]
fn config_precedence_stops_at_root_and_preserves_args() {
    let (dir, w) = tree();
    let r = w.root();
    let cwd = r.join("py");
    write(dir.path(), "pytest.ini", "[pytest]");
    write(r, "py/pyproject.toml", "[project]");
    assert!(find_config(r, &cwd).unwrap().unwrap().fallback);
    for (name, section) in [
        ("setup.cfg", "tool:pytest"),
        ("tox.ini", "pytest"),
        ("pyproject.toml", "tool.pytest.ini_options"),
        (".pytest.ini", "pytest"),
        ("pytest.ini", "pytest"),
        (".pytest.toml", "pytest"),
        ("pytest.toml", "pytest"),
    ] {
        let values = if name.ends_with("toml") {
            "addopts = [\n'-k', # ignore\n\"a b\",\n]\npythonpath = 'src lib'"
        } else {
            "addopts: -k\n  'a b'\npythonpath=src lib"
        };
        write(r, name, &format!("[{section}]\n{values}"));
        let c = find_config(r, &cwd).unwrap().unwrap();
        assert_eq!(c.path, r.join(name));
        assert_eq!(c.args("addopts"), ["-k", "a b"]);
        assert_eq!(c.args("pythonpath"), ["src", "lib"]);
    }
    write(r, "py/.pytest.ini", "");
    assert_eq!(
        find_config(r, &cwd).unwrap().unwrap().path,
        cwd.join(".pytest.ini")
    );
}

#[test]
fn file_discovery_respects_python_patterns_pdm_and_explicit_globs() {
    let (_dir, w) = tree();
    let r = w.root();
    write(
        r,
        "py/pytest.ini",
        "[pytest]\npython_files=case[!0].py\ntestpaths=spec\nnorecursedirs=old*",
    );
    for name in [
        "spec/case1.py",
        "spec/case0.py",
        "spec/__pypackages__/case1.py",
        "spec/older/case1.py",
        "spec/other.py",
        "spec/env/pyvenv.cfg",
        "spec/env/case1.py",
        "case2.py",
    ] {
        write(r, &format!("py/{name}"), "");
    }
    std::os::unix::fs::symlink(r, r.join("py/spec/back")).unwrap();
    let mut p = Project {
        cwd: "py".into(),
        ..Project::default()
    };
    let found = list_test_files(&w, &p).unwrap();
    assert_eq!(found.files, ["py/spec/case1.py"]);
    assert_eq!(found.skipped, ["py/spec/older"]);
    p.include = vec!["spec/**/other.py".into(), "spec/__pypackages__/*.py".into()];
    assert_eq!(
        list_test_files(&w, &p).unwrap().files,
        ["py/spec/__pypackages__/case1.py", "py/spec/other.py"]
    );
}

#[test]
fn only_explicit_or_local_python_and_portable_environment_keys() {
    let mut hashes = vec![];
    for version in ["1", "2"] {
        let (_dir, w) = tree();
        let r = w.root();
        let mut p = Project::default();
        write(r, "uv.lock", "");
        assert!(
            discover(&w, &p)
                .unwrap_err()
                .to_string()
                .contains("uv sync")
        );
        venv(r);
        let site = r.join(".venv/lib/python3.13/site-packages");
        write(
            &site,
            "pytest-9.0.dist-info/entry_points.txt",
            "[pytest11]\nfoo = test.foo:plugin",
        );
        write(&site, "a.pth", &format!("{}\nimport finder\n", r.display()));
        write(
            &site,
            "finder.py",
            "MAPPING: dict[str, str] = {'x': '/a'}\nF.map_module('y', '/b')",
        );
        let url = format!("app-{version}.dist-info/direct_url.json");
        write(
            &site,
            &url,
            &format!(
                r#"{{"url":"file://{}","dir_info":{{"editable":true}}}}"#,
                r.display()
            ),
        );
        let entry = format!("app-{version}.dist-info/entry_points.txt");
        let data = format!("# {}/src\n[pytest11]\nfoo = test.foo:plugin", r.display());
        write(&site, &entry, &data);
        let env = read_environment(&w, &p).unwrap();
        assert_eq!(env.core_environment(vec![]).node_version, "native");
        assert_eq!(env.runner_environment(vec![]).runner_version, "9.0");
        assert_eq!(env.plugins[0].module, "test.foo");
        assert_eq!(env.roots.mapped.len(), 2);
        assert_eq!(env.roots.pth_paths, [r]);
        hashes.push(env.hash.clone());
        write(r, "uv.lock", "changed");
        write(&site, "__pycache__/x", "");
        assert!(env.is_current().unwrap());
        write(&site, &entry, &data.replace("foo =", "other ="));
        assert!(!env.is_current().unwrap());
        assert_ne!(env.hash, read_environment(&w, &p).unwrap().hash);
        write(&site, &entry, &data);
        assert!(env.is_current().unwrap());
        write(&site, "a.pth", "other");
        assert!(!env.is_current().unwrap());
        assert_ne!(env.hash, read_environment(&w, &p).unwrap().hash);
        write(
            &site,
            &url,
            r#"{"url":"file:///outside","dir_info":{"editable":true}}"#,
        );
        assert!(read_environment(&w, &p).is_err());
        p.python = Some("missing".into());
        assert!(discover(&w, &p).is_err());
        fs::rename(r.join(".venv"), r.join("env")).unwrap();
        write(r, ".pdm-python", r.join("env/bin/python").to_str().unwrap());
        assert_eq!(
            discover(&w, &Project::default()).unwrap().source,
            Source::Pdm
        );
        p.python = Some("env".into());
        assert_eq!(discover(&w, &p).unwrap().source, Source::Declared);
    }
    assert_eq!(hashes[0], hashes[1]);
}

#[test]
fn default_walk_stays_in_project_and_reports_hidden_tests() {
    let (_dir, w) = tree();
    let root = w.root();
    for path in [
        "test_a.py",
        "nested/b_test.py",
        "nested/other.py",
        ".git/test_c.py",
        "build/test_d.py",
        "__pypackages__/test_e.py",
        ".venv/test_f.py",
        "nested/__pycache__/test_g.py",
    ] {
        write(root, path, "");
    }
    let listing = list_test_files(&w, &Project::default()).unwrap();
    assert_eq!(listing.files, ["nested/b_test.py", "test_a.py"]);
    assert_eq!(listing.skipped, ["build"]);
    let p = Project {
        exclude: vec!["nested/**".into()],
        ..Default::default()
    };
    assert_eq!(list_test_files(&w, &p).unwrap().files, ["test_a.py"]);
}

#[test]
fn pdm_only_suppresses_install_for_explicit_local_pep582_without_an_environment() {
    let (_dir, w) = tree();
    let p = Project {
        cwd: "app".into(),
        ..Project::default()
    };
    write(w.root(), "pdm.toml", "python.use_venv = false");
    let app = w.root().join("app");
    write(&app, "pdm.lock", "");
    let missing = || {
        discover(&w, &p)
            .unwrap_err()
            .downcast::<MissingEnvironment>()
            .unwrap()
    };
    for metadata in [
        "",
        "python.use_venv = true",
        "python.use_venv = 'false'",
        "[tool.pdm.python]\nuse_venv = false",
        "\"python.use_venv\" = false",
        "python.use_venv = false\n[broken",
    ] {
        write(&app, "pdm.toml", metadata);
        let state = missing();
        assert_eq!(state.command.as_deref(), Some("pdm install"));
        assert!(state.note.contains("pdm install"));
    }
    for metadata in [
        "python.use_venv = false",
        "[python]\nuse_venv = false # PEP 582",
        "python = { use_venv = false }",
    ] {
        write(&app, "pdm.toml", metadata);
        let MissingEnvironment { command, note } = missing();
        assert_eq!(command, None);
        assert!(!note.contains("pdm install"), "{note}");
        assert!(note.contains("app/pdm.toml") && note.contains("python.use_venv = false"));
        assert!(note.contains("PEP 582 (`__pypackages__`)"));
    }
    venv(&app);
    assert_eq!(discover(&w, &p).unwrap().source, Source::Venv);
}

#[test]
fn quoted_multiline_endings_do_not_hide_pep582() {
    let (_dir, w) = tree();
    write(w.root(), "pdm.lock", "");
    for suffix in super::QUOTED_SUFFIXES {
        let metadata = format!("python.use_venv = false\n[other]\n{suffix}");
        write(w.root(), "pdm.toml", &metadata);
        let state = discover(&w, &Project::default())
            .unwrap_err()
            .downcast::<MissingEnvironment>()
            .unwrap();
        assert_eq!(state.command, None, "{metadata}");
        assert!(state.note.contains("PEP 582"));
    }
}

use super::{fixture, write};
use squeal_graph::python::{
    Finder, ImportMode::*, Location, PytestGraphOptions, SearchSource, search_path, stdlib_names,
};

#[test]
fn import_modes_mark_only_inserted_dirs() {
    let root = fixture("small");
    let mut options = PytestGraphOptions::new(&root, &[]);
    options.pythonpath = vec![root.join("lib"), root.join("other"), root.clone()];
    let modules = [
        root.join("outcomes/test_pass.py"),
        root.join("tests/unit/test_core.py"),
    ];
    for (mode, order) in [
        (
            Prepend,
            "*outcomes lib other . stdlib packages/other/src src",
        ),
        (
            Append,
            "lib other . stdlib packages/other/src src *outcomes",
        ),
        (Importlib, "lib other . stdlib packages/other/src src"),
    ] {
        options.import_mode = mode;
        let path = search_path(&options, &modules);
        let paths = path
            .locations
            .iter()
            .map(|loc| match loc {
                Location::Stdlib(_) => "stdlib".to_string(),
                Location::Dir { dir, basedir } => format!(
                    "{}{}",
                    if *basedir { "*" } else { "" },
                    if dir == &root {
                        "."
                    } else {
                        dir.strip_prefix(&root).unwrap().to_str().unwrap()
                    }
                ),
            })
            .collect::<Vec<_>>();
        assert_eq!(paths.join(" "), order);
    }
}

#[test]
fn pin_environment_and_unmeasured_union() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut opts = PytestGraphOptions::new(root, &[]);
    opts.env = Some(root.join("env"));
    let names = || {
        let path = search_path(&opts, &[]);
        let Location::Stdlib(names) = path.locations[1] else {
            panic!()
        };
        (
            names.contains("distutils"),
            names.contains("_interpchannels"),
        )
    };
    assert_eq!(names(), (true, true));
    assert_eq!(stdlib_names(Some("3.12")), stdlib_names(None));
    write(root, ".python-version", "cpython-3.13.4\n");
    assert_eq!(names(), (false, true));
    write(
        root,
        "env/pyvenv.cfg",
        "version_info = 3.10.13\nversion = 3.13\n",
    );
    assert_eq!(names(), (true, false));
}

#[test]
fn pth_paths_and_finder_literals_are_data_not_executed() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let site = root.join("env/lib/python3.13/site-packages");
    let mut opts = PytestGraphOptions::new(root, &[]);
    opts.env = Some(root.join("env"));
    write(
        &site,
        "z.pth",
        "../../../../src\nimport\t_hook; _hook.install()\n",
    );
    write(
        &site,
        "a.pth",
        "# comment\n../../../../vendor  \n../../../../missing\n../../../../vendor\n",
    );
    write(&site, ".ignored.pth", "../../../../\n");
    write(root, "src/pkg.py", "");
    write(root, "vendor/v.py", "");
    write(
        &site,
        "_hook.py",
        "MAPPING: dict[str, str] = {'x': '/a', 'y': '/b'}\nF.map_module('z', '/lib/z.py')\nraise Exception()\n",
    );
    assert_eq!(search_path(&opts, &[]).source, SearchSource::Derived);
    write(root, "env/pyvenv.cfg", "version = 3.13.14");
    let path = search_path(&opts, &[]);
    assert_eq!(path.source, SearchSource::Environment);
    assert_eq!(
        path.locations
            .iter()
            .filter_map(|l| match l {
                Location::Dir { dir, .. } => Some(dir.clone()),
                _ => None,
            })
            .collect::<Vec<_>>(),
        [root.to_owned(), site, root.join("vendor"), root.join("src")]
    );
    assert_eq!(
        path.mapped
            .iter()
            .map(|m| (m.module.as_str(), m.finder))
            .collect::<Vec<_>>(),
        [
            ("x", Finder::Setuptools),
            ("y", Finder::Setuptools),
            ("z", Finder::Editables)
        ]
    );
}

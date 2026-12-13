use super::*;
use std::{ffi::OsStr, os::unix::fs::symlink};

pub(super) const CONFIG: &str = r#"{
    "complexity":{"threshold":27,"maxFileBytes":321},"lint":{"enabled":true},
    "nodeTest":[{"name":"node","include":["*.test.js"]}],
    "pytest":[{"name":"a","include":["a.py"]},{"name":"b","include":["b.py"]}]
}"#;

#[test]
fn temporary_inputs_are_unique_private_explicit_and_removed_on_error_too() {
    let (tmp, s, settings) = fixture();
    let mut paths = vec![];
    before_engine(&s, &settings, |env| {
        paths.push(env.temp().to_owned());
        assert_eq!(env.git(), settings.git);
        assert_eq!(env.home(), settings.home);
        assert_eq!(env.session_node(), Some(settings.node.as_path()));
        assert_eq!(env.vars().len(), 5);
        for k in ["TMPDIR", "TMP", "TEMP"] {
            assert_eq!(env.vars()[OsStr::new(k)], env.temp().as_os_str());
        }
        assert!(!env.temp().starts_with(&settings.root));
        assert_eq!(
            fs::metadata(env.temp()).unwrap().permissions().mode() & 0o7777,
            0o700
        );
        let second = before_engine(&s, &settings, |next| {
            paths.push(next.temp().to_owned());
            assert_ne!(env.temp(), next.temp());
            Err::<(), _>(Refusal::Busy)
        });
        assert_eq!(second, Err(Refusal::Busy));
        assert!(!paths[1].exists() && paths[0].exists());
        Ok(())
    })
    .unwrap();
    assert!(!paths[0].exists());
    let private = tmp.path().canonicalize().unwrap().join("private");
    fs::create_dir(&private).unwrap();
    fs::set_permissions(&private, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(
        environment(&s, &settings, &private).unwrap().temp(),
        private
    );
    let alias = private.with_file_name("alias");
    symlink(&private, &alias).unwrap();
    for path in [&settings.root, &alias, &private.join(".")] {
        assert!(matches!(
            environment(&s, &settings, path),
            Err(Refusal::Invalid)
        ));
    }
    fs::set_permissions(&private, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(
        environment(&s, &settings, &private),
        Err(Refusal::Invalid)
    ));
}

#[test]
fn settled_limits_and_only_configured_non_recording_kinds() {
    let (_tmp, _, settings) = fixture();
    let policy = |config: &str| {
        fs::write(settings.root.join("squeal.config.json"), config).unwrap();
        sides(&squeal_policy::load_policy(&settings.root))
    };
    let enabled = policy(CONFIG).unwrap();
    assert!(enabled.lint);
    let code = enabled.code.unwrap();
    assert_eq!((code.threshold, code.max_file_bytes), (27, 321));
    assert_eq!(enabled.not_measured, ["pytest"]);
    let off = CONFIG.replace("\"threshold\":27", "\"enabled\":false");
    let disabled = policy(&off).unwrap();
    assert!(disabled.code.is_none() && disabled.lint && disabled.not_measured.is_empty());
    let off = CONFIG.replace("\"lint\"", "\"coverage\":{\"enabled\":false},\"lint\"");
    assert!(policy(&off).unwrap().not_measured.is_empty());
    assert!(
        policy(r#"{"pytest":[{"name":"no include"}]}"#)
            .unwrap()
            .not_measured
            .is_empty()
    );
    assert!(matches!(
        policy(r#"{"complexity":{"threshold":1e21}}"#),
        Err(Refusal::TooLarge)
    ));
}

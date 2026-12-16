use super::*;

#[test]
fn parts_and_warm_edit_only_probe_requested_ancestors() {
    for config in [PLAIN, TYPED] {
        check_parts(config);
    }
}

fn check_parts(config: &str) {
    let Some(dir) = project(config) else { return };
    let root = dir.path();
    let mut p = EslintProvider::new(options(root));
    let mut rev = revision(root, 0, &FILES, FILE);
    let mut files = Vec::new();
    for i in 0..64 {
        let path = format!("src/widget{i}/index.js");
        fs::create_dir_all(root.join(format!("src/widget{i}"))).unwrap();
        fs::write(root.join(&path), "const x=1;").unwrap();
        rev.files.push((path.clone(), String::new()));
        files.push(LintFile {
            path,
            text: "const x=1;".into(),
            blob: None,
        });
    }
    p.prepare_configs(&rev.files);
    p.open(ObjectFormat::Sha1).unwrap();
    // Any probe of an unrelated folder would fail, including a failed read
    // rather than just a mismatch. Only the first two parts are requested.
    for i in 32..64 {
        fs::create_dir(root.join(format!("src/widget{i}/{ROOT}"))).unwrap();
    }
    for part in files[..32].chunks(16) {
        let paths: Vec<_> = part.iter().map(|f| f.path.clone()).collect();
        assert_eq!(p.inputs(&paths).unwrap().len(), 16);
        assert_eq!(p.lint(part).unwrap().results.len(), 16);
    }
    // A one-file refresh must not revisit even the rest of the last part.
    for i in 1..32 {
        fs::create_dir(root.join(format!("src/widget{i}/{ROOT}"))).unwrap();
    }
    files[0].text = "const y=4;".into();
    fs::write(root.join(&files[0].path), &files[0].text).unwrap();
    assert!(!p.prepare_configs(&rev.files));
    p.refresh(LintRefresh::None).unwrap();
    p.inputs(std::slice::from_ref(&files[0].path)).unwrap();
    p.lint(&files[..1]).unwrap();
    let err = p.verify_configs(&[&files[32].path]).unwrap_err();
    assert!(err.off.contains("src/widget32/eslint.config.mjs"), "{err}");
    fs::write(root.join("src/eslint.config.mjs"), PLAIN).unwrap();
    let err = p.lint(&files[..1]).unwrap_err();
    assert!(err.off.contains("src/eslint.config.mjs"), "{err}");
}

#[test]
fn first_typescript_snapshot_can_be_on_a_retained_instance() {
    let Some(dir) = project(PLAIN) else { return };
    let root = dir.path();
    fs::create_dir(root.join("other")).unwrap();
    fs::write(root.join("other/eslint.config.mjs"), TYPED).unwrap();
    fs::write(root.join("other/b.js"), "").unwrap();
    let mut p = EslintProvider::new(options(root));
    p.prepare_configs(&revision(root, 0, &[ROOT, FILE, "other/b.js"], FILE).files);
    p.open(ObjectFormat::Sha1).unwrap();
    // The nested config loads TS after open. Even seeing it in a lint reply
    // doesn't mean refreshed() has called typedTsconfigs() yet.
    let file = LintFile {
        path: "other/b.js".into(),
        text: String::new(),
        blob: None,
    };
    p.inputs(std::slice::from_ref(&file.path)).unwrap();
    let env = p.lint(&[file]).unwrap().environment;
    assert!(
        env.packages
            .iter()
            .any(|s| Path::new(s).ends_with("typescript"))
    );
    fs::copy(root.join("rules.mjs"), root.join(NESTED)).unwrap();
    let err = p.refresh(LintRefresh::None).unwrap_err();
    assert!(err.off.contains(NESTED), "{err}");
}

#[test]
fn respawn_during_inputs_checks_all_original_pins_before_answering() {
    let Some(dir) = project(TYPED) else { return };
    let root = dir.path();
    let mut p = EslintProvider::new(options(root));
    p.prepare_configs(&revision(root, 0, &FILES, FILE).files);
    p.open(ObjectFormat::Sha1).unwrap();
    p.close();
    fs::copy(root.join("rules.mjs"), root.join(NESTED)).unwrap();
    let err = p.inputs(&["root.js".into()]).unwrap_err();
    assert!(err.contains(NESTED), "{err}");
}

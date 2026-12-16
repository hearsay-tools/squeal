use super::*;

pub(super) fn project(config: &str) -> Option<tempfile::TempDir> {
    let dir = fixture("eslint")?;
    let root = dir.path();
    let ts = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../node_modules/.pnpm/typescript@6.0.3/node_modules/typescript");
    symlink(
        ts.canonicalize().unwrap(),
        root.join("node_modules/typescript"),
    )
    .unwrap();
    fs::create_dir_all(root.join("sub/deep")).unwrap();
    fs::write(root.join(FILE), "debugger;").unwrap();
    fs::write(root.join(ROOT), config).unwrap();
    fs::write(
        root.join("tsconfig.json"),
        r#"{"compilerOptions":{"allowJs":true},"files":["sub/deep/a.js"]}"#,
    )
    .unwrap();
    fs::write(
        root.join("rules.mjs"),
        "export default [{rules:{'no-debugger':'error'}}];",
    )
    .unwrap();
    Some(dir)
}

pub(super) fn direct(root: &Path, fails: bool) {
    let output = Command::new("node")
        .args([
            "node_modules/eslint/bin/eslint.js",
            "--format",
            "json",
            "--",
            FILE,
        ])
        .current_dir(root)
        .env_remove("EDIT")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(i32::from(fails)), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).contains("no-debugger"),
        fails
    );
}

// Change only the disk, after Node has answered and before the pass gets control.
pub(super) struct AfterRefresh<'a> {
    pub real: EslintProvider,
    pub edit: Option<&'a Path>,
}
impl LintProvider for AfterRefresh<'_> {
    fn prepare_configs(&mut self, files: &[(String, String)]) -> bool {
        self.real.prepare_configs(files)
    }
    fn open(&mut self, format: ObjectFormat) -> Result<LintDeclaration, LintOff> {
        self.real.open(format)
    }
    fn refresh(&mut self, level: LintRefresh) -> Result<LintSnapshot, LintOff> {
        let snapshot = self.real.refresh(level)?;
        if let Some(root) = self.edit.take() {
            assert_eq!(level, LintRefresh::None);
            fs::copy(root.join("rules.mjs"), root.join(NESTED)).unwrap();
        }
        Ok(snapshot)
    }
    fn inputs(
        &mut self,
        paths: &[String],
    ) -> Result<std::collections::BTreeMap<String, LintFileInputs>, String> {
        self.real.inputs(paths)
    }
    fn verify_configs(&self, paths: &[&str]) -> Result<(), LintOff> {
        self.real.verify_configs(paths)
    }
    fn lint(&mut self, files: &[LintFile]) -> Result<LintRunReport, LintOff> {
        self.real.lint(files)
    }
    fn close(&mut self) {
        self.real.close();
    }
}

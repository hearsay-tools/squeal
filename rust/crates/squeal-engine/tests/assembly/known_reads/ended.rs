//! 032-1417. A run that ends just as an edit arrives keeps no result. What it read
//! is recorded all the same, but not what its own key had from the imports: the
//! record names a file for good and in every worktree, so the test would stay its
//! reader once the import is gone.
use super::*;

/// The edits that take the result of the run of `<name>`.
const EDITS: [fn(&str) -> (String, &'static str); 2] = [
    |name| (format!("{name}.mjs"), "export default 1;// edited"),
    |name| (format!("{name}.test.mjs"), "// edited"),
];

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_test_that_lost_an_import_is_no_reader_after_an_edit_at_the_end_of_its_run() {
    for (n, edit) in EDITS.iter().enumerate() {
        let t = project(&format!("known-ended-{n}"), |_| String::new());
        FILES.iter().for_each(|name| hold(&t, name));
        let mut w = Watched::new(WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap());
        w.until("two run", |_| ran(&t).len() == 2);
        let name = ran(&t)[0].clone();
        let [file, module] = ["test.mjs", "mjs"].map(|end| format!("{name}.{end}"));
        let hosts = w.e.status().hosts;
        release(&t, &name);
        // Its process is gone, and the engine has not read its report.
        until(|| children(&hosts) == 1);
        let (path, text) = edit(&name);
        let old = fs::read_to_string(t.0.join("repo").join(&path)).unwrap();
        let text = if path == file {
            old + text
        } else {
            text.into()
        };
        t.write(&path, &text);
        assert!(!w.e.confirm_inputs(1000).unwrap());
        let rest = FILES.iter().filter(|n| **n != name);
        rest.for_each(|n| release(&t, n));
        w.until("its next run", |w| w.said(&file).contains(&PASS));
        w.settled();
        assert_eq!(w.said(&file), [(Decision::Stale, None), PASS], "{path}");

        // Without the import it runs once more, and then no edit of the module is its own.
        let text = "import test from 'node:test';test('works',()=>{});";
        t.write(&file, text);
        w.until("without the import", |w| w.said(&file).len() == 3);
        w.settled();
        let start = w.e.control().revision;
        t.write(&module, "export default 3;");
        w.until("the edit", |w| w.e.control().revision > start);
        w.settled();
        assert_eq!(w.said(&file).len(), 3, "after an edit of {path}");
        w.e.shutdown().unwrap();
    }
}

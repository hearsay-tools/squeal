
// ---- review of 18b58cf318 ----
const PLAIN: &str = r#"{"rules":{}}"#;
const OTHER: &str = r#"{"rules":{"eqeqeq":"off"}}"#;
fn starts(t: &Tree) -> usize {
    fs::read_to_string(t.root.with_file_name("starts")).unwrap_or_default().lines().count()
}
/// `a.js` has its answer. Then it is edited and the tool opens anew, with a config that no revision tells of.
fn edited() -> Tree {
    let mut t = Tree::new();
    let tool = t.root.with_file_name("tool");
    let dir = t.root.parent().unwrap().display().to_string();
    let text = TOOL
        .replace("config) echo", &format!("config) [ -e {dir}/slow ] && sleep 7; [ -e {dir}/dies ] && exit 7; echo"))
        .replace("lint) echo", &format!("lint) echo x >> {dir}/starts; echo"));
    assert_eq!(text.matches(&dir).count(), 3);
    fs::write(&tool, text).unwrap();
    t.write(CONFIG, PLAIN);
    t.write("a.js", "1;");
    t.revision(&[(CONFIG, PLAIN), ("a.js", "1;")]);
    t.pass();
    assert_eq!(t.judged(), Some(blob("1;")));
    t.lint = lint::Lint::new("/unused".into());
    t.input.env = Tree::env(&t.root);
    t.write("a.js", "2;");
    t.revision(&[(CONFIG, PLAIN), ("a.js", "2;")]);
    t.write(CONFIG, OTHER);
    t
}
fn mark(t: &Tree, name: &str) -> std::path::PathBuf {
    let path = t.root.with_file_name(name);
    fs::write(&path, "").unwrap();
    path
}
fn rests(t: &mut Tree) {
    for _ in 0..4 {
        if t.pass().wake_at.is_none() { break; }
    }
    eprintln!("R1225 judged new {} old {} starts {}", t.judged() == Some(blob("2;")), t.judged() == Some(blob("1;")), starts(t));
    assert_eq!(t.judged(), Some(blob("2;")));
    let n = starts(t);
    for _ in 0..5 { t.pass(); }
    t.revision(&[(CONFIG, PLAIN), ("a.js", "2;")]);
    for _ in 0..3 { t.pass(); }
    eprintln!("R1225 starts {n} then {}", starts(t));
    assert_eq!(starts(t), n, "linted again");
}
#[test]
fn review_load_timeout() {
    let mut t = edited();
    let slow = mark(&t, "slow");
    let p = t.pass();
    eprintln!("R1225 first pass {p:?}");
    assert!(p.wake_at.is_some());
    fs::remove_file(slow).unwrap();
    t.write(CONFIG, PLAIN);
    rests(&mut t);
}
#[test]
fn review_load_timeout_then_restart() {
    let mut t = edited();
    let slow = mark(&t, "slow");
    t.pass();
    fs::remove_file(slow).unwrap();
    t.write(CONFIG, PLAIN);
    t.lint = lint::Lint::new("/unused".into());
    rests(&mut t);
}
#[test]
fn review_tool_dies_while_it_opens() {
    let mut t = edited();
    let dies = mark(&t, "dies");
    let p = t.lint.run(&t.db, &t.input).unwrap();
    eprintln!("R1225 died {p:?}");
    fs::remove_file(dies).unwrap();
    t.write(CONFIG, PLAIN);
    // A tool that is off opens again when a config is told of.
    t.revision(&[(CONFIG, "{}"), ("a.js", "2;")]);
    t.write(CONFIG, "{}");
    for _ in 0..4 { t.lint.run(&t.db, &t.input).unwrap(); }
    eprintln!("R1225 judged new {}", t.judged() == Some(blob("2;")));
    assert_eq!(t.judged(), Some(blob("2;")));
}
#[test]
fn review_never_at_rest_then_more_edits() {
    let mut t = edited();
    for _ in 0..12 { assert!(t.pass().wake_at.is_some()); }
    // A later revision has another file; the first edit is still in the list.
    t.write("b.js", "3;");
    t.revision(&[(CONFIG, PLAIN), ("a.js", "2;"), ("b.js", "3;")]);
    for _ in 0..3 { assert!(t.pass().wake_at.is_some()); }
    assert_eq!(starts(&t), 1);
    t.write(CONFIG, PLAIN);
    for _ in 0..4 { if t.pass().wake_at.is_none() { break; } }
    eprintln!("R1225 judged new {} starts {}", t.judged() == Some(blob("2;")), starts(&t));
    assert_eq!(t.judged(), Some(blob("2;")));
}

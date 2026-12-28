// Review-only peer of the unchanged-input acceptance test.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn review_a_cut_run_does_not_keep_a_completed_file_after_its_input_moves() {
    let t = Scratch::new("review-cut-moved");
    let mut e = many(&t, "import {readdirSync} from 'node:fs';readdirSync('shared/.tmp');");
    fs::create_dir_all(t.0.join("repo/shared/.tmp")).unwrap();
    t.write("shared/.tmp/one", "1");
    settled(&mut e);
    gated_run(&t, &mut e);
    t.write("shared/.tmp/two", "2");
    t.write("other.test.mjs", "import {it,expect} from 'vitest';it('other changed',()=>expect(1).toBe(0));");
    t.write("leaf.mjs", "export default 2;");
    let seen = follow(&mut e);
    assert!(!seen.kept.iter().any(|f| f == "other.test.mjs"), "{seen:?}");
    let file = e.status().files.into_iter().find(|f| f.file.path == "other.test.mjs").unwrap();
    assert!(file.current);
    assert!(file.known.unwrap().states.iter().any(|s| s.outcome == Outcome::Fail));
    e.shutdown().unwrap();
}

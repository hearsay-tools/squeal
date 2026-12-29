#[test]
fn review_pnpm_parent_replaced_by_link() {
    for stepwise in [false,true] {
        let t=Trees::new(&format!("review-parent-{stepwise}"));
        let path="node_modules/.pnpm/p/node_modules/p/file";
        t.write(&format!("tree/{path}"),"before");
        t.write("tree/node_modules/.pnpm/q/node_modules/p/file","after");
        let root=t.root(stepwise);
        assert_eq!(text(&root,path).unwrap(),"before");
        fs::rename(t.0.join("tree/node_modules/.pnpm/p"),t.0.join("tree/node_modules/.pnpm/old-p")).unwrap();
        t.link("tree/node_modules/.pnpm/p","q");
        assert_eq!(text(&root,path).unwrap(),"after");
        eprintln!("ROW pnpm_parent_link stepwise={stepwise} observed=after");
    }
}


#[test]
fn review1357_name_during_optional_warning() {
    for linked in [false,true] {
        for (command,wanted) in [
            (": > src/late", "src/late"),
            ("mv db/new db/later", "db/later"),
            ("/usr/bin/git add -f out/build", "out/build"),
        ] {
            let mut t = Tree::new("late",linked);
            t.listing.set_moving(true);
            t.write("src/new", "");
            t.settle();
            t.full();
            t.listing.set_moving(false);
            let arm = t.tmp.join("ls-files");
            fs::write(&arm,format!("/usr/bin/git \"$@\" || exit 1\n{command} || exit 1\necho \"warning: could not open directory 'gone/': No such file or directory\" >&2\nexit 0\n")).unwrap();
            t.full();
            assert!(!arm.exists());
            assert!(matches!(t.listing.membership.as_ref().unwrap().listed,crate::listing::git::Listed::Unclear));
            assert!(!t.known("an optional listing warned"));
            let names=t.names(true);
            assert!(names.raw.split(|&v| v==0).any(|s| s==wanted.as_bytes()));
            t.rest();
            t.known("after recovery");
            println!("optional list: linked={linked}, {wanted} found");
        }
    }
}

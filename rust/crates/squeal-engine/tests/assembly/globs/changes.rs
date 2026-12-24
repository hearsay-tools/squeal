//! What can happen to the files a glob finds.
use super::{Change, GLOB, git};
use std::fs;

pub(super) const IGNORED: &[Change] = &[
    Change {
        what: "an ignored file appears",
        make: |r| fs::write(r.join("src/parts/a.gen.mjs"), "export default 3;").unwrap(),
        moves: true,
    },
    Change {
        what: "it changes",
        make: |r| fs::write(r.join("src/parts/a.gen.mjs"), "export default 4;").unwrap(),
        moves: true,
    },
    Change {
        what: "it leaves",
        make: |r| fs::remove_file(r.join("src/parts/a.gen.mjs")).unwrap(),
        moves: true,
    },
];

pub(super) const TREE: &[Change] = &[
    Change {
        what: "a folder with a file",
        make: |r| {
            fs::create_dir(r.join("src/parts/new")).unwrap();
            fs::write(r.join("src/parts/new/three.mjs"), "export default 3;").unwrap();
        },
        moves: true,
    },
    Change {
        what: "a rename",
        make: |r| fs::rename(r.join("src/parts/new"), r.join("src/parts/old")).unwrap(),
        moves: true,
    },
    Change {
        what: "an ignored folder with a file",
        make: |r| {
            fs::create_dir(r.join("src/parts/out")).unwrap();
            fs::write(r.join("src/parts/out/four.mjs"), "export default 4;").unwrap();
        },
        moves: true,
    },
    Change {
        what: "a second file in the ignored folder",
        make: |r| fs::write(r.join("src/parts/out/five.mjs"), "export default 5;").unwrap(),
        moves: true,
    },
    Change {
        what: "the ignored folder leaves",
        make: |r| fs::remove_dir_all(r.join("src/parts/out")).unwrap(),
        moves: true,
    },
];

pub(super) const UNNAMED: &[Change] = &[
    Change {
        what: "an ignored folder without a match",
        make: |r| {
            fs::create_dir_all(r.join("src/parts/out/in")).unwrap();
            fs::write(r.join("src/parts/out/read.txt"), "").unwrap();
        },
        moves: false,
    },
    Change {
        what: "a match in it",
        make: |r| fs::write(r.join("src/parts/out/in/four.mjs"), "export default 4;").unwrap(),
        moves: true,
    },
];

pub(super) const LINKS: &[Change] = &[
    Change {
        what: "a link to a file",
        make: |r| std::os::unix::fs::symlink("one.mjs", r.join("src/parts/link.mjs")).unwrap(),
        moves: true,
    },
    Change {
        what: "an ignored link to a file",
        make: |r| std::os::unix::fs::symlink("one.mjs", r.join("src/parts/l.gen.mjs")).unwrap(),
        moves: true,
    },
    Change {
        what: "the ignored link leaves",
        make: |r| fs::remove_file(r.join("src/parts/l.gen.mjs")).unwrap(),
        moves: true,
    },
];

pub(super) const BRANCH: &[Change] = &[
    Change {
        what: "a new branch without a file",
        make: |r| {
            git(r, &["checkout", "-qb", "two"]);
            git(r, &["rm", "-q", "src/parts/sub/two.mjs"]);
            git(r, &["commit", "-qm", "two"]);
        },
        moves: true,
    },
    Change {
        what: "back, with an ignored file",
        make: |r| {
            git(r, &["checkout", "-q", "-"]);
            fs::write(r.join("src/parts/a.gen.mjs"), "export default 3;").unwrap();
        },
        moves: true,
    },
];

pub(super) const MODULE: &[Change] = &[
    Change {
        what: "another folder",
        make: |r| {
            let glob = "import.meta.glob('./*.mjs',{eager:true,import:'default'})";
            let text = format!("export const found = Object.keys({glob});");
            fs::write(r.join("src/index.mjs"), text).unwrap();
        },
        moves: true,
    },
    Change {
        what: "no glob",
        make: |r| fs::write(r.join("src/index.mjs"), "export const found = 1;").unwrap(),
        moves: true,
    },
    Change {
        what: "the glob again",
        make: |r| {
            fs::write(
                r.join("src/index.mjs"),
                format!("export const found = {GLOB};"),
            )
            .unwrap()
        },
        moves: true,
    },
    Change {
        what: "a glob in a matched file",
        make: |r| {
            let text =
                "export default Object.keys(import.meta.glob('../../../other/*.mjs')).join();";
            fs::create_dir(r.join("other")).unwrap();
            fs::write(r.join("src/parts/sub/two.mjs"), text).unwrap();
        },
        moves: true,
    },
    Change {
        what: "an ignored file for that glob",
        make: |r| fs::write(r.join("other/b.gen.mjs"), "").unwrap(),
        moves: true,
    },
];

pub(super) const TOGETHER: &[Change] = &[
    Change {
        what: "an ignored file and an edit elsewhere",
        make: |r| {
            fs::write(r.join("src/parts/a.gen.mjs"), "export default 3;").unwrap();
            fs::write(r.join("n.mjs"), "//").unwrap();
        },
        moves: true,
    },
    Change {
        what: "an ignored file for a deleted one",
        make: |r| {
            fs::remove_file(r.join("src/parts/one.mjs")).unwrap();
            fs::write(r.join("src/parts/b.gen.mjs"), "export default 4;").unwrap();
        },
        moves: true,
    },
    Change {
        what: "an ignored file beside a new one",
        make: |r| {
            fs::write(r.join("src/parts/one.mjs"), "export default 5;").unwrap();
            fs::write(r.join("src/parts/c.gen.mjs"), "export default 6;").unwrap();
        },
        moves: true,
    },
    Change {
        what: "one goes and another comes",
        make: |r| {
            fs::rename(r.join("src/parts/a.gen.mjs"), r.join("src/parts/d.gen.mjs")).unwrap();
        },
        moves: true,
    },
];

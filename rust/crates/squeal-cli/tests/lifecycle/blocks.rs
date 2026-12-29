//! 032-1137: remove finds the managed instruction files init can write.
use super::{Repo, fs};
use std::os::unix::fs::{PermissionsExt, symlink};

const BLOCK: &str = "<!-- squeal:begin v1 -->\nmanaged\n<!-- squeal:end -->\n";

#[test]
fn untracked_and_tracked_files_and_ignored_root_files_round_trip() {
    let r = Repo::new();
    let root = &r.root;
    fs::create_dir(root.join("docs")).unwrap();
    fs::create_dir(root.join(".claude")).unwrap();
    fs::write(root.join(".gitignore"), "CLAUDE.local.md\n.claude/\n").unwrap();
    let file = root.join("docs/CLAUDE.md");
    let original = "# Docs\r\n\r\nKeep this instruction.\r\n";
    fs::write(&file, original).unwrap();
    r.git(&["add", "docs/CLAUDE.md"]);
    for path in [
        "docs/AGENTS.md",
        "docs/CLAUDE.md",
        "CLAUDE.local.md",
        ".claude/CLAUDE.md",
    ] {
        r.run(&["init", "--block", path], 0);
        assert!(
            fs::read_to_string(root.join(path))
                .unwrap()
                .contains("<!-- squeal:begin")
        );
    }
    fs::set_permissions(&file, fs::Permissions::from_mode(0o640)).unwrap();
    for path in ["docs/other.md", "docs/CLAUDE.local.md"] {
        fs::write(root.join(path), BLOCK).unwrap();
    }
    let text = String::from_utf8(r.run(&["remove"], 0).stdout).unwrap();
    assert!(
        text.contains(
            "docs/AGENTS.md (it held only the Squeal block: the deletion is a change to commit)"
        ),
        "{text}"
    );
    for path in ["docs/AGENTS.md", "CLAUDE.local.md", ".claude/CLAUDE.md"] {
        assert!(!root.join(path).exists(), "{text}");
    }
    for path in ["docs/other.md", "docs/CLAUDE.local.md"] {
        assert_eq!(fs::read_to_string(root.join(path)).unwrap(), BLOCK);
    }
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
    assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o640);
}

#[test]
fn names_one_target_once_and_leaves_an_unterminated_block_intact() {
    let r = Repo::new();
    let docs = r.root.join("docs");
    fs::create_dir(&docs).unwrap();
    symlink("CLAUDE.md", docs.join("AGENTS.md")).unwrap();
    let target = docs.join("CLAUDE.md");
    fs::write(&target, format!("intro\n\n{BLOCK}tail\r\n")).unwrap();
    let broken = "intro\n\n<!-- squeal:begin v1 -->\nhalf\n";
    fs::write(docs.join("CLAUDE.local.md"), broken).unwrap();
    let text = String::from_utf8(r.run(&["remove", "--config"], 3).stdout).unwrap();
    assert_eq!(
        text.matches("docs/CLAUDE.md: the Squeal block (a change to commit)")
            .count(),
        1,
        "{text}"
    );
    assert!(docs.join("AGENTS.md").is_symlink());
    assert_eq!(fs::read_to_string(target).unwrap(), "intro\n\ntail\r\n");
    assert!(text.contains("docs/CLAUDE.local.md: its Squeal block begins at line 3 with no end marker; delete it by hand"), "{text}");
    assert_eq!(
        fs::read_to_string(docs.join("CLAUDE.local.md")).unwrap(),
        broken
    );
}

#[test]
fn refuses_links_out_of_the_worktree_including_a_linked_parent() {
    let r = Repo::new();
    let outside = r.root.parent().unwrap().join("CLAUDE.md");
    fs::write(&outside, BLOCK).unwrap();
    symlink(&outside, r.root.join("AGENTS.md")).unwrap();
    symlink("..", r.root.join(".claude")).unwrap();
    let text = String::from_utf8(r.run(&["remove"], 3).stdout).unwrap();
    for name in ["AGENTS.md", ".claude/CLAUDE.md"] {
        assert!(text.contains(name), "{text}");
    }
    assert_eq!(fs::read_to_string(outside).unwrap(), BLOCK);
    assert!(r.root.join("AGENTS.md").is_symlink());
    assert!(r.root.join(".claude").is_symlink());
}

#[test]
fn a_link_to_a_shared_in_tree_instruction_file_follows_the_real_target() {
    let r = Repo::new();
    let docs = r.root.join("docs");
    fs::create_dir(&docs).unwrap();
    let target = r.root.join("shared.md");
    fs::write(&target, "original\n").unwrap();
    symlink(&target, r.root.join("alias")).unwrap();
    symlink("../alias", docs.join("AGENTS.md")).unwrap();
    r.run(&["init", "--block", "docs/AGENTS.md"], 0);
    let text = String::from_utf8(r.run(&["remove"], 0).stdout).unwrap();
    assert!(text.contains("shared.md: the Squeal block"), "{text}");
    assert_eq!(fs::read_to_string(target).unwrap(), "original\n");
    assert!(docs.join("AGENTS.md").is_symlink());
}

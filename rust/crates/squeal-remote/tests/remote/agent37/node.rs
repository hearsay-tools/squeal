use super::{env, executable, fake_ssh};
use squeal_remote::{provider::SshTarget, providers::agent37::bootstrap::ensure_node};
use std::{fs, os::unix::fs::symlink};
#[test]
fn node_profile_links_only_present_binaries_and_enables_only_yarn() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fake_ssh(root);
    let home = root.join("instance");
    let bin = home.join(".local/node-v99.1.2/bin");
    let links = home.join(".local/bin");
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(&links).unwrap();
    for tool in ["node", "npm", "npx"] {
        executable(&bin.join(tool), "echo v99.1.2");
    }
    symlink(bin.join("corepack"), links.join("corepack")).unwrap();
    let e = env(root, &[]);
    let ssh = SshTarget {
        destination: "node@box".into(),
        ..Default::default()
    };
    let provision = || ensure_node(&e, &ssh, "old-node", "v99.1.2", 5000, None).unwrap();
    assert_eq!(provision(), bin.join("node").to_str().unwrap());
    for tool in ["node", "npm", "npx"] {
        assert_eq!(fs::read_link(links.join(tool)).unwrap(), bin.join(tool));
    }
    assert!(!links.join("corepack").is_symlink());
    executable(
        &bin.join("corepack"),
        include_str!("../../../../../../test/contracts/remote-bootstrap/corepack.sh"),
    );
    provision();
    assert_eq!(
        fs::read_link(links.join("corepack")).unwrap(),
        bin.join("corepack")
    );
    assert_eq!(
        fs::read_to_string(home.join("enabled")).unwrap(),
        format!("enable\n--install-directory\n{}\nyarn\n", links.display())
    );
    for name in ["yarn", "yarnpkg"] {
        assert_eq!(
            fs::read_link(links.join(name)).unwrap(),
            std::path::Path::new("/usr/bin/true")
        );
    }
    for name in ["pnpm", "pnpx"] {
        assert!(!links.join(name).exists() && !links.join(name).is_symlink());
    }
    let pnpm = home.join("my-pnpm");
    executable(&pnpm, "echo custom");
    symlink(&pnpm, links.join("pnpm")).unwrap();
    provision();
    assert_eq!(fs::read_link(links.join("pnpm")).unwrap(), pnpm);
    assert_eq!(
        fs::read_to_string(home.join(".profile"))
            .unwrap()
            .matches("# squeal-node")
            .count(),
        1
    );
}
#[test]
fn installer_selects_gzip_or_xz_and_checks_the_chosen_archive_offline() {
    // Only the tools below are visible remotely. No network or system Node.
    for (xz, extension, flag) in [(false, "gz", "-xzf"), (true, "xz", "-xJf")] {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fake_ssh(root);
        for tool in [
            "sh", "grep", "mktemp", "mkdir", "rm", "ln", "touch", "cat", "mv", "chmod",
        ] {
            let path = ["/bin", "/usr/bin"]
                .map(|d| std::path::Path::new(d).join(tool))
                .into_iter()
                .find(|p| p.exists())
                .unwrap();
            symlink(path, root.join(tool)).unwrap();
        }
        executable(&root.join("gzip"), "exit 1");
        if xz {
            executable(&root.join("xz"), "exit 1");
        }
        executable(&root.join("uname"), "echo x86_64");
        executable(
            &root.join("curl"),
            r#"file=${2##*/}
echo "$file" >> "$HOME/fetched"
case "$1" in -fsSLO) echo "$file" > "$file" ;; *) echo "checksum  node-v99.1.2-linux-x64.tar.$EXT" ;; esac"#,
        );
        executable(
            &root.join("sha256sum"),
            r#"read -r hash file
[ "$1" = -c ] && [ "$hash" = checksum ] && [ -f "$file" ] || exit 1
echo "$file" > "$HOME/verified""#,
        );
        executable(
            &root.join("tar"),
            r#"[ "$2" = "$(cat "$HOME/verified")" ] && [ "$3" = -C ] || exit 1
echo "$1" > "$HOME/flag"
mkdir -p "$4/bin"
printf '#!/bin/sh\necho v99.1.2\n' > "$4/bin/node"
chmod +x "$4/bin/node""#,
        );
        let e = env(
            root,
            &[("PATH", root.to_str().unwrap()), ("EXT", extension)],
        );
        let ssh = SshTarget {
            destination: "root@box".into(),
            ..Default::default()
        };
        ensure_node(&e, &ssh, "old-node", "v99.1.2", 5000, None).unwrap();
        assert_eq!(
            fs::read_to_string(root.join("instance/fetched")).unwrap(),
            format!("node-v99.1.2-linux-x64.tar.{extension}\nSHASUMS256.txt\n")
        );
        assert_eq!(
            fs::read_to_string(root.join("instance/flag"))
                .unwrap()
                .trim(),
            flag
        );
    }
}

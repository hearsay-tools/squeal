//! Which arguments of a process name code it runs, and whether its
//! executable is an interpreter (032-446).
const NODE_VALUES: [&str; 16] = [
    "-r",
    "--require",
    "--import",
    "--loader",
    "--experimental-loader",
    "-e",
    "--eval",
    "-p",
    "--print",
    "-C",
    "--conditions",
    "--title",
    "--input-type",
    "--disable-warning",
    "--env-file",
    "--env-file-if-exists",
];
/// The arguments that can name code a process runs: a Node preload, -e code
/// or script, a shell script or -c code. Anything after them is data for that
/// code. `None`: an option this cannot place, so the whole command line counts.
pub(super) fn code_args(node: bool, argv: &[String]) -> Option<Vec<&str>> {
    let mut out = vec![];
    let mut i = 1;
    while let Some(a) = argv.get(i).map(String::as_str) {
        if a == "--" || !a.starts_with('-') || a == "-" {
            out.extend(if a == "--" {
                argv.get(i + 1).map(String::as_str)
            } else {
                Some(a)
            });
            return Some(out);
        }
        if let Some((_, value)) = a
            .split_once('=')
            .filter(|(name, _)| node && name.len() > 2 && name.starts_with("--"))
        {
            out.push(value);
            i += 1;
            continue;
        }
        let flags = a.len() > 1 && a[1..].bytes().all(|b| b.is_ascii_alphabetic());
        let unplaced = if node {
            !NODE_VALUES.contains(&a)
        } else {
            !flags || a.contains('o')
        };
        if unplaced {
            return None;
        }
        if node || a.contains('c') {
            i += 1;
            out.extend(argv.get(i).map(String::as_str));
            if !node || matches!(a, "-e" | "--eval" | "-p" | "--print") {
                return Some(out);
            }
        }
        i += 1;
    }
    Some(out)
}

#[derive(PartialEq)]
pub(super) enum Interpreter {
    Node,
    Shell,
    Unknown,
}
/// The executable, not argv[0], which a title replaces and a path with
/// spaces splits. One this cannot inspect counts as an interpreter.
pub(super) fn interpreter(pid: i64) -> Option<Interpreter> {
    #[cfg(target_os = "linux")]
    let exe =
        std::fs::read_link(format!("/proc/{pid}/exe")).map(|p| p.to_string_lossy().into_owned());
    #[cfg(not(target_os = "linux"))]
    let exe = std::process::Command::new("ps")
        .args(["-p", &pid.to_string(), "-o", "comm="])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim_end().to_owned())
        .ok_or(());
    let Ok(exe) = exe else {
        return Some(Interpreter::Unknown);
    };
    let name = exe
        .trim_end_matches(" (deleted)")
        .rsplit('/')
        .next()
        .unwrap_or("");
    if name.strip_prefix("node").is_some_and(|v| {
        v.trim_start_matches("js")
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b'.')
    }) {
        Some(Interpreter::Node)
    } else if matches!(
        name,
        "sh" | "bash" | "dash" | "zsh" | "ksh" | "mksh" | "ash" | "busybox"
    ) {
        Some(Interpreter::Shell)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn args(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| (*w).to_owned()).collect()
    }
    #[test]
    fn code_args_place_scripts_preloads_and_data() {
        let hook = args(&[
            "node",
            "--disable-warning=X",
            "--import",
            "data:x",
            "/p/dist/a.mjs",
            "/p/dist/b.mjs",
        ]);
        assert_eq!(
            code_args(true, &hook),
            Some(vec!["X", "data:x", "/p/dist/a.mjs"])
        );
        let eval = args(&["node", "-e", "code", "/p/dist/a.mjs"]);
        assert_eq!(code_args(true, &eval), Some(vec!["code"]));
        assert_eq!(
            code_args(true, &args(&["node", "--inspect", "/p/dist/a.mjs"])),
            None
        );
        let run = args(&["/bin/sh", "/p/hooks/run", "node", "/p/dist/a.mjs"]);
        assert_eq!(code_args(false, &run), Some(vec!["/p/hooks/run"]));
        assert_eq!(
            code_args(false, &args(&["sh", "-ec", "exec x", "/p/dist/a.mjs"])),
            Some(vec!["exec x"])
        );
        assert_eq!(
            code_args(false, &args(&["sh", "-o", "x", "/p/hooks/run"])),
            None
        );
    }
}

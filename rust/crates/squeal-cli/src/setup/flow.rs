use super::{args::Choices, plan::Plan, *};
use crate::init;

pub(super) fn run(root: &Path, plan: Plan, mut c: Choices, io: &mut Io<'_>) -> u8 {
    let explicit = c.groups();
    c.slow.retain(|g| g != "none");
    if let Err(e) = normalize(root, &mut c, &plan.tests, io, "setup") {
        let _ = writeln!(io.stderr, "squeal setup: {e}; nothing changed");
        return 1;
    }
    let p = &plan.json;
    let _ = write!(io.stdout, "{}", format::text(p));
    if !questions::answer(p, &mut c, explicit, io) {
        let _ = writeln!(
            io.stderr,
            "\nsqueal setup: no terminal to ask on; rerun on a terminal, or with --yes to take the defaults (one flag per choice to change one); nothing changed"
        );
        return 1;
    }
    let _ = writeln!(io.stdout);
    let mut code = apply(root, &mut c, io, true);
    if code != 0 {
        let _ = writeln!(
            io.stderr,
            "squeal setup: stopped; what is listed above was written"
        );
        return code;
    }
    if c.trust && init::harness(root, "codex", true, true, io) != 0 {
        let _ = writeln!(
            io.stderr,
            "squeal setup: Codex trust was not given; squeal init --harness codex --trust retries it"
        );
        code = 1;
    }
    if c.harnesses.iter().any(|h| h == "codex") && init::codex::prepare(&p["codexRuntime"], io) != 0
    {
        code = 1;
    }
    if c.warmup {
        let warm = warmup(root, io);
        if code == 0 {
            code = warm;
        }
    }
    changes(root, p, &c.blocks, io);
    let _ = writeln!(
        io.stdout,
        "\nFor checks, lint, inputs and AGENTS.md edits fitted to this repository, run /squeal:setup in Claude Code or Antigravity, $squeal:setup in Codex."
    );
    code
}
/// Wave 11a-3: replace only this function with live warmup and its ignored-read and slow
/// candidate lines. No daemon is started yet; skipping is not a successful test verdict.
fn warmup(_root: &Path, io: &mut Io<'_>) -> u8 {
    let _ = writeln!(
        io.stdout,
        "\nsqueal setup: skipped warm-up: this build has no live daemon; run squeal warmup when available"
    );
    0
}
fn normalize(
    root: &Path,
    c: &mut Choices,
    files: &[String],
    io: &mut Io<'_>,
    cmd: &str,
) -> Result<(), String> {
    for line in config::normalize(root, c, files)? {
        let _ = writeln!(io.stdout, "squeal {cmd}: {line}");
    }
    Ok(())
}
fn validate(root: &Path, c: &mut Choices, io: &mut Io<'_>) -> Result<Plan, String> {
    let plan = plan::read(root, &[], false, io)?;
    for g in gates::selected(&plan.json["gates"], &c.gates)? {
        block::checked(root, s(&g["file"]))?;
    }
    for file in &c.blocks {
        block::edit(root, file, &plan.json["runners"], false)?;
    }
    normalize(root, c, &plan.tests, io, "init")?;
    config::check(root, c)?;
    Ok(plan)
}
pub(crate) fn apply(root: &Path, c: &mut Choices, io: &mut Io<'_>, setup: bool) -> u8 {
    let plan = match validate(root, c, io) {
        Ok(p) => p,
        Err(e) => {
            let _ = writeln!(io.stderr, "squeal init: {e}; nothing changed");
            return 1;
        }
    };
    for i in 0..c.harnesses.len().max(c.blocks.len()).max(1) {
        if let Some(h) = c.harnesses.get(i) {
            let code = init::harness(root, h, !setup && c.trust, c.yes, io);
            if code != 0 {
                let _ = writeln!(io.stderr, "squeal init: the setup choices were not applied");
                return code;
            }
        }
        match edits(root, &plan, c, i) {
            Ok(lines) => {
                for line in lines {
                    let _ = writeln!(io.stdout, "squeal init: {line}");
                }
            }
            Err(e) => {
                let _ = writeln!(
                    io.stderr,
                    "squeal init: could not apply the setup choices: {e}"
                );
                return 1;
            }
        }
    }
    0
}
fn edits(root: &Path, plan: &Plan, c: &Choices, i: usize) -> Result<Vec<String>, String> {
    let mut out = vec![];
    if i == 0 {
        let chosen = gates::selected(&plan.json["gates"], &c.gates)?;
        gates::apply(root, &chosen)?;
        for gate in chosen {
            out.push(format!("reworded gate line {}", s(&gate["id"])));
        }
        for (id, edit) in &c.gates {
            if !edit {
                out.push(format!("kept gate line {id}"));
            }
        }
    }
    if let Some(file) = c.blocks.get(i) {
        out.push(block::edit(root, file, &plan.json["runners"], true)?);
    }
    if i == 0 {
        out.extend(config::edit(root, c, plan)?);
    }
    Ok(out)
}
fn changes(root: &Path, p: &Value, blocks: &[String], io: &mut Io<'_>) {
    let mut files = vec![];
    for f in list(&p["instructions"]) {
        unique(&mut files, s(&f["path"]));
        for a in strings(&f["aliases"]) {
            unique(&mut files, a);
        }
    }
    for b in blocks {
        unique(&mut files, b.as_str());
    }
    let mut managed = vec!["squeal.config.json", ".claude/settings.json"];
    managed.extend(&files);
    for gate in list(&p["gates"]) {
        unique(&mut managed, s(&gate["file"]));
    }
    let read =
        |args: &[&str], paths: &[&str]| git(root, &[args, paths].concat()).unwrap_or_default();
    let stat = read(&["diff", "--stat", "--"], &managed);
    let status = read(
        &["status", "--porcelain", "--untracked-files=all", "--"],
        &managed,
    );
    let untracked = status
        .lines()
        .filter_map(|line| line.strip_prefix("?? "))
        .collect::<Vec<_>>();
    let mut diff = if files.is_empty() {
        String::new()
    } else {
        read(&["diff", "--"], &files)
    };
    for f in files {
        if untracked.contains(&f) {
            diff += &read(&["diff", "--no-index", "--", "/dev/null", f], &[]);
        }
    }
    let _ = write!(
        io.stdout,
        "\nChanges:\n{}",
        if stat.is_empty() {
            "  none to tracked files\n"
        } else {
            &stat
        }
    );
    if !diff.is_empty() {
        let _ = write!(io.stdout, "\n{diff}");
    }
    let changed = read(&["diff", "--name-only", "--"], &managed);
    if changed.is_empty() && untracked.is_empty() {
        let _ = writeln!(io.stdout, "\nNothing to commit.");
        return;
    }
    let _ = writeln!(
        io.stdout,
        "\nCommit these when they look right; squeal setup never commits:"
    );
    for file in changed.lines().chain(untracked.iter().copied()) {
        let _ = writeln!(io.stdout, "  {file}");
    }
    if untracked.contains(&"squeal.config.json") {
        let _ = writeln!(
            io.stdout,
            "Other worktrees read squeal.config.json only once it is committed."
        );
    }
}

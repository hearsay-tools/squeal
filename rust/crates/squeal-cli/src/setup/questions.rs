//! Question order and defaults are part of the CLI. In particular, --yes never rewrites
//! a gate, and a partial build-output group defaults to keeping every file.
use super::{args::Choices, *};
use squeal_json::to_string as number;
use std::io::IsTerminal;

struct Picker<'a> {
    out: &'a mut dyn Write,
    defaults: bool,
    interactive: bool,
}
impl Picker<'_> {
    fn pick(&mut self, text: &str, default: bool, yes: &str, no: &str) -> bool {
        let (first, second) = if default { (yes, no) } else { (no, yes) };
        if self.defaults {
            let _ = writeln!(self.out, "{text}\n  {first} (default, --yes)");
            return default;
        }
        let _ = writeln!(self.out, "\n{text}\n  1. {first} (default)\n  2. {second}");
        if !self.interactive {
            return default;
        }
        for _ in 0..3 {
            let _ = write!(self.out, "Choice [1]: ");
            let _ = self.out.flush();
            let mut answer = String::new();
            if std::io::stdin().read_line(&mut answer).is_err() {
                return default;
            }
            let answer = answer.trim();
            if answer.is_empty() || answer == "1" || answer.eq_ignore_ascii_case(first) {
                return default;
            }
            if answer == "2" || answer.eq_ignore_ascii_case(second) {
                return !default;
            }
            let _ = writeln!(self.out, "Answer 1 to 2, or press Enter for 1.");
        }
        default
    }
}
fn name(id: &str) -> &'static str {
    match id {
        "claude-code" => "Claude Code",
        "codex" => "Codex",
        _ => "Antigravity",
    }
}
fn harnesses(p: &Value, c: &mut Choices, ask: &mut Picker<'_>) {
    let mut selected = vec![];
    for h in list(&p["harnesses"]) {
        let id = s(&h["id"]);
        if !c.harnesses.is_empty() {
            if c.harnesses.iter().any(|a| a == id) {
                selected.push(id.into());
            }
            continue;
        }
        let on = yes(&h["onPath"]);
        let plugin = &h["plugin"];
        let installation = if plugin.is_null() {
            "plugin not installed".into()
        } else {
            format!(
                "plugin {}{}",
                s(&plugin["version"]),
                if yes(&plugin["disabled"]) {
                    ", disabled"
                } else {
                    ""
                }
            )
        };
        let question = format!(
            "Set up {} here ({}on the PATH, {installation})?",
            name(id),
            if on { "" } else { "not " }
        );
        if ask.pick(&question, on || !plugin.is_null(), "yes", "no") {
            selected.push(id.into());
        }
    }
    c.harnesses = selected;
    if !c.blocks.is_empty() {
        c.blocks.retain(|b| b != "none");
        return;
    }
    for f in list(&p["instructions"]) {
        let readers = strings(&f["harnesses"])
            .into_iter()
            .filter(|h| c.harnesses.iter().any(|id| id == h))
            .map(name)
            .collect::<Vec<_>>();
        if readers.is_empty() {
            continue;
        }
        let path = s(&f["path"]);
        let by = readers.join(" and ");
        let b = &f["block"];
        let write = match s(&b["state"]) {
            "outdated" => {
                let v = number(&b["version"]);
                ask.pick(&format!("{path} (read by {by}) holds the Squeal block v{v}, which is outdated. Upgrade it?"),true,"upgrade it",&format!("keep v{v}"))
            }
            "absent" => {
                let named = list(&p["squealMentions"])
                    .iter()
                    .find(|m| m["file"] == path);
                let already = named
                    .map(|m| {
                        format!(
                            " It already names Squeal at line {}: {}",
                            number(&m["line"]),
                            s(&m["text"]).trim()
                        )
                    })
                    .unwrap_or_default();
                let missing = if yes(&f["exists"]) {
                    ""
                } else {
                    "; it does not exist yet"
                };
                ask.pick(
                    &format!("Write the Squeal block to {path} (read by {by}{missing})?{already}"),
                    named.is_none(),
                    "write it",
                    "no block",
                )
            }
            _ => false,
        };
        if write {
            c.blocks.push(path.into());
        }
    }
}
fn exclude_question(g: &Value, glob: &str, total: usize, kept: usize) -> String {
    let e = &g["exclude"];
    let outputs = list(&g["buildOutputs"]);
    let globs = strings(&e["globs"]);
    let keys = format::exclude_keys(e);
    let what = if outputs.len() == 1 {
        "a build output"
    } else {
        "build outputs"
    };
    let named = total - kept;
    let mut q = if kept == 0 {
        format!(
            "{} ({total} files) tests {what} Squeal does not produce:\n",
            globs.join(", ")
        )
    } else {
        format!(
            "{glob} ({total} files): {named} {} {what} Squeal does not produce:\n",
            if named == 1 { "tests" } else { "test" }
        )
    };
    for output in outputs {
        let evidence = list(&output["evidence"])
            .iter()
            .map(|e| s(&e["detail"]))
            .collect::<Vec<_>>()
            .join("; ");
        q += &format!(
            "    {}{}: {evidence}\n",
            s(&output["path"]),
            if yes(&output["exists"]) {
                ""
            } else {
                " (not built here)"
            }
        );
    }
    if kept > 0 {
        q += if named == 1 {
            "  It, as --exclude takes it:\n"
        } else {
            "  They, as --exclude takes them:\n"
        };
        for g in globs {
            q += &format!("    {g}\n");
        }
    }
    q +=
        "Squeal never builds, so a result against a build it cannot see is tied to no code state. ";
    if kept == 0 {
        let inputs = if list(&g["declaredInputs"]).is_empty() {
            ""
        } else {
            "; their inputs entries go too"
        };
        q += &format!(
            "No keeps them a slow candidate. Leave these tests to CI and to runs after a build ({keys}{inputs})?"
        );
    } else {
        q += &format!(
            "The {kept} other{} name no build output and stay slow candidates; no keeps all {total}. Leave the {named} to CI and to runs after a build ({keys})?",
            if kept == 1 { "" } else { "s" }
        );
    }
    q
}
fn groups(p: &Value, c: &mut Choices, ask: &mut Picker<'_>) {
    for g in list(&p["slow"]["groups"]) {
        if yes(&g["declaredSlow"]) {
            continue;
        }
        let glob = format!("{}/**", s(&g["dir"]));
        let total = list(&g["files"]).len();
        let mut left = total;
        let e = &g["exclude"];
        let kept = list(&e["kept"]).len();
        if !e.is_null()
            && ask.pick(
                &exclude_question(g, &glob, total, kept),
                kept == 0,
                "exclude",
                "keep",
            )
        {
            c.exclude
                .extend(strings(&e["globs"]).into_iter().map(str::to_owned));
            left = kept;
            if left == 0 {
                continue;
            }
        }
        let question = format!(
            "{glob} ({left} {}files: {}). Run these tests in the slow tier?",
            if left == total { "" } else { "other " },
            strings(&g["reasons"]).join("; ")
        );
        if ask.pick(&question, yes(&g["defaultSlow"]), "slow", "not slow") {
            c.slow.push(glob);
        }
    }
}
pub(super) fn answer(p: &Value, c: &mut Choices, explicit_groups: bool, io: &mut Io<'_>) -> bool {
    let interactive = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let mut ask = Picker {
        out: io.stdout,
        defaults: c.yes,
        interactive,
    };
    let _ = writeln!(ask.out);
    if !interactive && !c.yes {
        let _ = writeln!(ask.out, "Questions, the default first:");
    }
    harnesses(p, c, &mut ask);
    for gate in list(&p["gates"]) {
        let id = s(&gate["id"]);
        if gate["proposed"].is_null() || c.gates.iter().any(|(g, _)| g == id) {
            continue;
        }
        let q = format!(
            "Gate line {id}:\n    {}\n  reworded:\n    {}\n  Reword it?",
            s(&gate["text"]).trim(),
            s(&gate["proposed"]).trim()
        );
        c.gates
            .push((id.into(), ask.pick(&q, false, "reword", "keep")));
    }
    if !explicit_groups {
        groups(p, c, &mut ask);
    }
    let t = &p["codexTrust"];
    c.trust=c.trust&&c.harnesses.iter().any(|h|h=="codex")&&t["state"]=="untrusted"&&ask.pick(&format!("Codex has not trusted {} of the plugin's {} hooks, and skips them silently. Have Codex trust them (once per user)?",number(&t["untrusted"]),number(&t["hooks"])),true,"yes","no");
    if c.warmup {
        let w = &p["warmup"];
        let count = w["withoutCurrentResult"].as_i64().unwrap_or_default();
        let later = if count <= 100 {
            String::new()
        } else {
            format!(
                " {count} have no current result, so it can take long; squeal warmup runs it later."
            )
        };
        c.warmup=ask.pick(&format!("Warm up now: run all {} test files on this terminal's daemon, current ones too, to record the ignored paths each reads?{later}",number(&w["testFiles"])),count<=100,"yes","no");
    }
    c.yes || interactive
}

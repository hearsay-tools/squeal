//! 019 D6: the live phase decides which files are left, not a second read
//! of policy. Policy supplies only the group names and the command to print.
use super::*;
use squeal_policy::{ResolvedGroup, SLOW_GROUP, facts::PolicyFacts, load_policy};
use squeal_text::words::{plural, shell_word};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Left {
    pub files: Vec<Value>,
    pub why: &'static str,
    pub text: String,
}

pub(super) fn describe(a: &Answer, cwd: &Path, cmd: &str, entries: &mut [Value]) -> Left {
    let mut left = Left::default();
    let selected = &a.selected.files;
    if !selected.iter().any(selection::File::left) {
        return left;
    }
    let root = Path::new(s(&a.status["worktreeRoot"]));
    let policy = PolicyFacts::of(root, &load_policy(root));
    let mut groups = BTreeMap::<usize, Vec<usize>>::new();
    for (i, f) in selected.iter().enumerate().filter(|(_, f)| f.left()) {
        let file = &f.row.test_file;
        left.files.push(file.json());
        if let Ok(policy) = &policy {
            let index =
                policy.owner_of(&file.project, &file.path.encode_utf16().collect::<Vec<_>>());
            groups.entry(index).or_default().push(i);
        }
    }
    left.why = "every selected test file waits for its group's moment";
    let Ok(policy) = policy else {
        left.text = "the group's settings could not be read".into();
        return left;
    };
    let mut clauses = vec![];
    let mut only_slow = true;
    for (index, ids) in groups {
        let group = &policy.groups()[index];
        only_slow &= group.name == SLOW_GROUP;
        if group.at == "edit" {
            // Settings moved since the page. Never suggest the wrong group.
            clauses.push("the group's settings changed during this wait".to_owned());
            continue;
        }
        let name = group.name.to_string();
        let slow = name == SLOW_GROUP;
        let target = if slow { "--slow" } else { &name };
        let command = format!("{cmd} run {target}");
        let what = if slow {
            "slow".into()
        } else {
            format!("in the {name} group")
        };
        let when = match group.at.as_str() {
            Some("manual") => "waits for",
            Some("commit") => "run at each commit or on",
            _ => "run when the agent pauses or on",
        };
        for &i in &ids {
            insert(
                &mut entries[i],
                "reason",
                format!("{what}, {when} `{command}`"),
            );
            insert(&mut entries[i], "command", &command);
        }
        let files = ids.iter().map(|&i| &entries[i]).collect::<Vec<_>>();
        clauses.push(clause(group, &command, &files, root, cwd));
    }
    if only_slow {
        left.why = "every selected test file is slow";
    }
    left.text = clauses.join("; ");
    left
}

fn clause(
    group: &ResolvedGroup,
    command: &str,
    files: &[&Value],
    root: &Path,
    cwd: &Path,
) -> String {
    let count = files.len();
    let (verb, them, results) = if count == 1 {
        ("waits", "it", "its result")
    } else {
        ("wait", "them", "their results")
    };
    let other = match group.at.as_str() {
        Some("manual") => "",
        Some("commit") => "a commit or ",
        _ => "a pause or ",
    };
    let total = plural(count as f64, &format!("{} test file", group.name));
    let mut shown = files
        .iter()
        .take(10)
        .map(|f| details::label(f))
        .collect::<Vec<_>>()
        .join(", ");
    if count > 10 {
        shown += &format!(" and {} more", count - 10);
    }
    let what = format!(
        "{total} {verb} for {other}`{command}`, which this wait does not hold for: {shown}"
    );
    let narrow = group.name != SLOW_GROUP && count <= 10;
    let mut paths = Vec::new();
    if narrow {
        for f in files {
            let mut path = crate::code::relative(cwd, root, s(&f["path"]));
            if path.starts_with('-') {
                path.insert_str(0, "./");
            }
            let word = shell_word(&path.as_str().into()).to_string();
            if !paths.contains(&word) {
                paths.push(word);
            }
        }
    }
    paths.push("--wait 60000".into());
    let run = format!("`{command} {}`", paths.join(" "));
    if group.stop_requires {
        format!(
            "{what}; this repository requires {them} before you finish: {run} runs and waits for {them}"
        )
    } else {
        let now = if narrow || other.is_empty() {
            format!("runs {them} now and ")
        } else {
            String::new()
        };
        format!(
            "{what}; this repository does not require {them} before you finish; {run} {now}waits for {results}"
        )
    }
}

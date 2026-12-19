//! Shared choice syntax, with different defaults for `setup` and `init`.
#[derive(Default)]
pub(crate) struct Choices {
    pub harnesses: Vec<String>,
    pub blocks: Vec<String>,
    pub gates: Vec<(String, bool)>,
    pub slow: Vec<String>,
    pub inputs: Vec<(String, String)>,
    pub exclude: Vec<String>,
    pub yes: bool,
    pub trust: bool,
    pub warmup: bool,
    pub launcher: bool,
}
impl Choices {
    pub fn groups(&self) -> bool {
        !(self.slow.is_empty() && self.inputs.is_empty() && self.exclude.is_empty())
    }
    pub fn any(&self) -> bool {
        self.groups() || !self.blocks.is_empty() || !self.gates.is_empty()
    }
}

pub(crate) const INIT_USAGE: &str = "Usage: squeal init [--harness claude-code]
       squeal init --harness codex [--print-launcher-config | --trust [--yes]]
       squeal init --harness antigravity
       Setup choices, any harness: [--block <file|none>] [--gate <id>=<reword|keep>]...
         [--slow <glob>]... [--input <test glob>=<input glob|none>]... [--exclude <test glob>]...
";
const HARNESS: [&str; 3] = ["claude-code", "codex", "antigravity"];

pub(crate) fn choices(args: &[String], setup: bool) -> Result<Choices, String> {
    let mut c = Choices {
        warmup: setup,
        trust: setup,
        ..Default::default()
    };
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--yes" => {
                c.yes = true;
                continue;
            }
            "--print-launcher-config" if !setup => {
                c.launcher = true;
                continue;
            }
            "--trust" if !setup => {
                c.trust = true;
                continue;
            }
            "--no-trust" if setup => {
                c.trust = false;
                continue;
            }
            "--no-warmup" if setup => {
                c.warmup = false;
                continue;
            }
            "--json" if setup => return Err("--json goes with --plan or --check".into()),
            _ => {}
        }
        let (key, inline) = split(arg);
        if !matches!(
            key,
            "--harness" | "--block" | "--gate" | "--slow" | "--input" | "--exclude"
        ) {
            return Err(format!("unknown argument \"{arg}\""));
        }
        let v = inline.or_else(|| args.next().map(String::as_str));
        if !setup && key == "--harness" {
            c.harnesses = vec![
                v.ok_or("--harness takes claude-code, codex or antigravity")?
                    .into(),
            ];
            continue;
        }
        let v = v
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("{key} takes a value"))?;
        match key {
            "--harness" if HARNESS.contains(&v) || v == "none" => c.harnesses.push(v.into()),
            "--harness" => {
                return Err(format!(
                    "--harness takes claude-code, codex, antigravity or none, not \"{v}\""
                ));
            }
            "--block" if !setup && !c.blocks.is_empty() => {
                return Err("--block is given once".into());
            }
            "--block" => c.blocks.push(v.into()),
            "--gate" => match v.rsplit_once('=') {
                Some((id, choice @ ("reword" | "keep"))) if !id.is_empty() => {
                    c.gates.push((id.into(), choice == "reword"))
                }
                _ => {
                    return Err(format!(
                        "--gate takes <id>=reword or <id>=keep, not \"{v}\""
                    ));
                }
            },
            "--input" => match v.split_once('=') {
                Some((test, input)) if !test.is_empty() && !input.is_empty() => {
                    c.inputs.push((test.into(), input.into()))
                }
                _ => {
                    return Err(format!(
                        "--input takes <test glob>=<input glob>, not \"{v}\""
                    ));
                }
            },
            "--slow" => c.slow.push(v.into()),
            _ => c.exclude.push(v.into()),
        }
    }
    if setup {
        for (flag, list, other) in [
            ("block", &c.blocks, 0),
            ("harness", &c.harnesses, 0),
            ("slow", &c.slow, c.inputs.len()),
        ] {
            if list.iter().any(|v| v == "none") && list.len() + other > 1 {
                return Err(format!("--{flag} none goes alone"));
            }
        }
    } else {
        if c.harnesses.is_empty() {
            c.harnesses.push("claude-code".into());
        }
        let h = c.harnesses[0].as_str();
        if !HARNESS.contains(&h) {
            return Err(format!(
                "unknown harness \"{h}\": claude-code, codex or antigravity"
            ));
        }
        if c.launcher && h != "codex" {
            return Err("--print-launcher-config needs --harness codex".into());
        }
        if c.trust && h != "codex" {
            return Err("--trust needs --harness codex".into());
        }
        if c.yes && !c.trust {
            return Err("--yes needs --trust".into());
        }
        if c.trust && c.launcher {
            return Err("--trust and --print-launcher-config are separate commands".into());
        }
    }
    Ok(c)
}
pub(super) fn split(arg: &str) -> (&str, Option<&str>) {
    arg.split_once('=')
        .map_or((arg, None), |(a, b)| (a, Some(b)))
}

use std::collections::HashMap;

pub(super) const USAGE: &str = "usage: squeal ci select [--base <ref>] [--to <commit>] [--export <file|ref>]... [--runner <name>] [--project <name>]... [--target-node <ver>] [--target-platform <os>] [--target-arch <arch>] [--match-runner-env] [--format json|list|args] [-z] [--relative-to-cwd] [--out <file>] [--shards <n> | --target-seconds <s> [--max-shards <n>]] [--shard <i>/<n>] [--github-output]\n";
const VALUED: &[&str] = &[
    "--base",
    "--to",
    "--export",
    "--runner",
    "--project",
    "--target-node",
    "--target-platform",
    "--target-arch",
    "--format",
    "--out",
    "--shards",
    "--target-seconds",
    "--max-shards",
    "--shard",
];

#[derive(Default)]
pub(super) struct Args<'a> {
    values: HashMap<&'a str, Vec<&'a str>>,
    pub runner_env: bool,
    pub nul: bool,
    pub relative: bool,
    pub github: bool,
    pub shards: Shards,
    pub pick: Option<(usize, usize)>,
}

#[derive(Default, Clone, Copy)]
pub(super) enum Shards {
    #[default]
    None,
    Fixed(usize),
    Dynamic {
        seconds: f64,
        max: usize,
    },
}

impl<'a> Args<'a> {
    pub fn all(&self, name: &str) -> &[&'a str] {
        self.values.get(name).map_or(&[], Vec::as_slice)
    }
    pub fn one(&self, name: &str) -> Option<&'a str> {
        self.all(name).first().copied()
    }
    pub fn format(&self) -> &str {
        self.one("--format").unwrap_or("json")
    }

    pub fn parse(args: &'a [String]) -> Result<Self, String> {
        let mut a = Self::default();
        let mut tokens = args.iter().map(String::as_str);
        while let Some(arg) = tokens.next() {
            match arg {
                "--match-runner-env" => a.runner_env = true,
                "-z" => a.nul = true,
                "--relative-to-cwd" => a.relative = true,
                "--github-output" => a.github = true,
                _ => {
                    let (name, value) = arg
                        .split_once('=')
                        .map_or((arg, None), |(n, v)| (n, Some(v)));
                    if !VALUED.contains(&name) {
                        return Err(format!("unknown argument \"{arg}\""));
                    }
                    let value = value
                        .or_else(|| tokens.next())
                        .filter(|v| !v.is_empty() && !v.starts_with("--"))
                        .ok_or_else(|| format!("{name} takes a value"))?;
                    a.values.entry(name).or_default().push(value);
                }
            }
        }
        for &name in VALUED {
            if !matches!(name, "--export" | "--project") && a.all(name).len() > 1 {
                return Err(format!("{name} is given more than once"));
            }
        }
        match a.format() {
            "json" | "list" | "args" => (),
            format => return Err(format!("--format {format}: use json, list or args")),
        }
        if a.nul && a.format() == "json" {
            return Err("-z needs --format list or args".into());
        }
        if a.relative && a.format() != "list" {
            return Err("--relative-to-cwd needs --format list".into());
        }
        if a.format() == "args" && a.one("--runner") == Some("vitest") {
            return Err("--format args refuses vitest: run the manifest with squeal ci record --select <manifest>".into());
        }
        a.shards = a.request()?;
        if let Some(text) = a.one("--shard") {
            let (i, n) = text
                .split_once('/')
                .and_then(|(i, n)| positive(i).zip(positive(n)))
                .filter(|(i, n)| i <= n)
                .ok_or_else(|| format!("--shard {text}: write <i>/<n> with 1 <= i <= n"))?;
            match a.shards {
                Shards::Fixed(m) if m != n => {
                    return Err(format!("--shard {text} disagrees with --shards {m}"));
                }
                Shards::None => a.shards = Shards::Fixed(n),
                _ => (),
            }
            a.pick = Some((i, n));
        }
        Ok(a)
    }

    fn request(&self) -> Result<Shards, String> {
        let fixed = self.one("--shards");
        let target = self.one("--target-seconds");
        let max = self.one("--max-shards");
        if fixed.is_some() && target.is_some() {
            return Err("--shards and --target-seconds exclude each other".into());
        }
        if max.is_some() && target.is_none() {
            return Err("--max-shards needs --target-seconds".into());
        }
        if let Some(s) = fixed {
            return positive(s)
                .map(Shards::Fixed)
                .ok_or_else(|| "--shards takes a whole number from 1".into());
        }
        let Some(s) = target else {
            return Ok(Shards::None);
        };
        let seconds = s
            .parse::<f64>()
            .ok()
            .filter(|x| *x > 0.0 && s.split('.').all(digits))
            .ok_or("--target-seconds takes a number above 0")?;
        let max = positive(max.unwrap_or("8")).ok_or("--max-shards takes a whole number from 1")?;
        Ok(Shards::Dynamic { seconds, max })
    }
}

pub(super) fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}
fn positive(s: &str) -> Option<usize> {
    s.parse()
        .ok()
        .filter(|&n| (1..=1_000_000).contains(&n) && digits(s))
}

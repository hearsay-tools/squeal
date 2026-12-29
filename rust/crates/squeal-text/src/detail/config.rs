//! The configuration lines: the keys a runtime does not apply (`ignoredConfigLines`,
//! `src/core/status/ignored-config.ts`, row 011-275) and the config problems
//! (`configProblemsLine`, `config-problems.ts`, with `describeProblems` and `unknownKey` of
//! `daemon/config-file.ts`). The reads that make them (`loadPolicy`, `ignoredConfigOf`) and this
//! runtime's version (`squealVersion()`, `own`) are inputs.

use squeal_json::{JsString, Value};

use crate::decode::{Decoded, Fields, list, one_of, text, texts};
use crate::js;
use crate::words::{PATHS_NAMED, list_paths};

pub use squeal_policy::POLICY_FILE;

/// `IgnoredConfigRule`: by `command` (a key this runtime does not know) or `daemon` (one an
/// older daemon does not apply).
#[derive(Debug, Clone, PartialEq)]
pub struct IgnoredConfigRule {
    pub key: JsString,
    pub by_daemon: bool,
    pub version: JsString,
    pub added_in: Option<JsString>,
    pub cost: Option<JsString>,
    pub daemon_version: Option<JsString>,
}

impl IgnoredConfigRule {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(IgnoredConfigRule {
            key: f.req("key", text)?,
            by_daemon: f.req("by", |v, w| {
                one_of(v, w, &[("command", false), ("daemon", true)])
            })?,
            version: f.req("version", text)?,
            added_in: f.opt("addedIn", text)?,
            cost: f.opt("cost", text)?,
            daemon_version: f.opt("daemonVersion", text)?,
        })
    }
}

/// The result fields both lines read, of a snapshot or an unavailable status.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigView {
    pub config_problems: Option<Vec<JsString>>,
    pub config_fallback: Option<JsString>,
    pub ignored_config: Option<Vec<IgnoredConfigRule>>,
}

impl ConfigView {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(ConfigView {
            config_fallback: f.opt("configFallback", text)?,
            config_problems: f.opt("configProblems", texts)?,
            ignored_config: f.opt("ignoredConfig", |v, w| {
                list(v, w, IgnoredConfigRule::decode)
            })?,
        })
    }
}

/// `ignoredConfigLines(result, command, own)`: one line per group of unknown keys (by version
/// and live daemon, in first-seen order), then one per key an older daemon leaves out.
pub fn ignored_config_lines(c: &ConfigView, command: &JsString, own: &JsString) -> Vec<JsString> {
    let rules = c.ignored_config.as_deref().unwrap_or_default();
    let mut unknown: Vec<(JsString, Vec<&IgnoredConfigRule>)> = Vec::new();
    for rule in rules.iter().filter(|r| !r.by_daemon) {
        let group = js![
            rule.version,
            " ",
            rule.daemon_version.clone().unwrap_or_default()
        ];
        match unknown.iter_mut().find(|(g, _)| *g == group) {
            Some((_, list)) => list.push(rule),
            None => unknown.push((group, vec![rule])),
        }
    }
    let mut out: Vec<JsString> = unknown
        .iter()
        .map(|(_, group)| unknown_line(group, command))
        .collect();
    out.extend(rules.iter().filter(|r| r.by_daemon).map(|r| {
        let added = match &r.added_in {
            None => js![", which does not apply it"],
            Some(added) => js![", older than ", added, ", which added it"],
        };
        let cost = match &r.cost {
            None => JsString::new(),
            Some(cost) => js![" Cost: ", cost, "."],
        };
        js![
            "Not applied: ",
            POLICY_FILE,
            " key \"",
            r.key,
            "\": the daemon runs squeal ",
            r.version,
            added,
            ".",
            cost,
            " `",
            command,
            " stop`, then `",
            command,
            " start`, starts squeal ",
            own,
            " in its place."
        ]
    }));
    out
}

/// `unknownLine(rules, command)`: the keys one runtime does not know.
fn unknown_line(rules: &[&IgnoredConfigRule], command: &JsString) -> JsString {
    let first = rules[0];
    let one = rules.len() == 1;
    let it = if one { "it" } else { "them" };
    let quoted: Vec<JsString> = rules.iter().map(|r| js!["\"", r.key, "\""]).collect();
    let keys = list_paths(&quoted, PATHS_NAMED);
    let daemon = match &first.daemon_version {
        None => JsString::new(),
        Some(v) => js![
            "; the daemon runs squeal ",
            v,
            ", and whether it applies ",
            it,
            " is not known"
        ],
    };
    js![
        "Not applied: ",
        POLICY_FILE,
        " ",
        if one { "key" } else { "keys" },
        " ",
        keys,
        " ",
        if one { "is" } else { "are" },
        " unknown to squeal ",
        first.version,
        ", the version that read ",
        it,
        " here: ",
        if one {
            "a typo, or a key"
        } else {
            "typos, or keys"
        },
        " a newer Squeal added. Validation goes on without ",
        it,
        daemon,
        ". `",
        command,
        " setup --check` names each problem; `",
        command,
        " update` installs the newest Squeal, and a session keeps the version it started on until it restarts."
    ]
}

/// `configProblemsLine(result, command)`: the problems, but an unknown key
/// `ignoredConfigLines` names, with the command that checks the config.
pub fn config_problems_line(c: &ConfigView, command: &JsString) -> Vec<JsString> {
    let named: Vec<JsString> = c
        .ignored_config
        .iter()
        .flatten()
        .filter(|r| !r.by_daemon)
        .map(|r| js!["unknown key \"", r.key, "\""])
        .collect();
    let problems: Vec<JsString> = c
        .config_problems
        .iter()
        .flatten()
        .filter(|p| !named.contains(p))
        .cloned()
        .collect();
    if problems.is_empty() {
        return Vec::new();
    }
    let label = if problems.len() == 1 {
        "Config problem"
    } else {
        "Config problems"
    };
    vec![js![
        label,
        ": ",
        POLICY_FILE,
        ": ",
        crate::js::join(&problems, "; "),
        "; ",
        c.config_fallback
            .clone()
            .unwrap_or_else(|| "the defaults apply in their place".into()),
        " (`",
        command,
        " setup --check` names each)"
    ]]
}

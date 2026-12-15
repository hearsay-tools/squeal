//! A connect records facts by command and argument, never by glob. Route the
//! current policy against those facts, including after reload (026 D13.2).
pub use crate::ssh::{missing_there, ssh_look};
use squeal_json::{Value, quote};
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct CommandNeed {
    pub command: String,
    pub version: Option<String>,
}
#[derive(Default, Debug)]
pub struct CommandNeeds {
    pub all: Vec<CommandNeed>,
    pub files: Vec<(String, Vec<CommandNeed>)>,
}

/// Normalize the *validated* `requires.commands` leaf from squeal-policy.
pub fn command_needs(value: &Value) -> Option<CommandNeeds> {
    fn list(value: &Value) -> Option<Vec<CommandNeed>> {
        value
            .as_array()?
            .iter()
            .map(|entry| {
                let command = entry.as_str().or_else(|| entry["command"].as_str())?;
                let version = match entry.get("version") {
                    Some(v) => Some(v.as_str()?.into()),
                    None => None,
                };
                Some(CommandNeed {
                    command: command.into(),
                    version,
                })
            })
            .collect()
    }
    let mut needs = CommandNeeds::default();
    if let Some(map) = value.as_object() {
        for (glob, entries) in map.iter() {
            if glob == "*" {
                needs.all = list(entries)?;
            } else {
                needs.files.push((glob.as_str()?.into(), list(entries)?));
            }
        }
    } else {
        needs.all = list(value)?;
    }
    Some(needs)
}

impl CommandNeeds {
    fn entries(&self) -> impl Iterator<Item = &CommandNeed> {
        self.all
            .iter()
            .chain(self.files.iter().flat_map(|(_, needs)| needs))
    }
    pub fn names(&self) -> Vec<String> {
        let mut seen = HashSet::new();
        self.entries()
            .filter(|n| seen.insert(&n.command))
            .map(|n| n.command.clone())
            .collect()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct VersionFact {
    pub command: String,
    pub version: String,
    pub here: Option<String>,
    pub there: Option<String>,
}
impl VersionFact {
    /// A missing local command compares nothing.
    pub fn difference(&self) -> Option<(&str, &str)> {
        self.here
            .as_deref()
            .zip(self.there.as_deref())
            .filter(|(here, there)| here != there)
    }
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct CommandsThere {
    pub checked: Vec<String>,
    pub missing: Vec<String>,
    pub versions: Vec<VersionFact>,
}
impl CommandsThere {
    pub fn version_fact(&self, need: &CommandNeed) -> Option<&VersionFact> {
        let arg = need.version.as_ref()?;
        self.versions
            .iter()
            .find(|f| f.command == need.command && &f.version == arg)
    }
}

pub trait CommandLook {
    fn missing(&mut self, commands: &[String]) -> Result<Vec<String>, String>;
    fn version(&mut self, command: &str, version: &str) -> Result<String, String>;
    fn version_here(&mut self, command: &str, version: &str) -> Option<String>;
}

#[derive(Debug, PartialEq, Eq)]
pub enum CommandError {
    Refusal(String),
    Probe(String),
}

pub fn commands_there(
    needs: &CommandNeeds,
    look: &mut impl CommandLook,
) -> Result<CommandsThere, CommandError> {
    let checked = needs.names();
    if checked.is_empty() {
        return Ok(CommandsThere::default());
    }
    let missing = look.missing(&checked).map_err(CommandError::Probe)?;
    let mut all_missing = Vec::new();
    for need in &needs.all {
        if missing.contains(&need.command) {
            unique(&mut all_missing, need.command.clone());
        }
    }
    if !all_missing.is_empty() {
        return Err(CommandError::Refusal(format!(
            "tests need {}; not found on PATH there",
            all_missing.join(", ")
        )));
    }
    let mut facts = CommandsThere {
        checked,
        missing,
        versions: vec![],
    };
    let mut differ = vec![];
    for (i, need) in needs.entries().enumerate() {
        let Some(arg) = &need.version else { continue };
        if facts.missing.contains(&need.command) || facts.version_fact(need).is_some() {
            continue;
        }
        let here = look.version_here(&need.command, arg);
        let there = here
            .as_ref()
            .map(|_| look.version(&need.command, arg))
            .transpose()
            .map_err(CommandError::Probe)?;
        let fact = VersionFact {
            command: need.command.clone(),
            version: arg.clone(),
            here,
            there,
        };
        // All global needs precede file needs, so each differing pair counts once.
        if i < needs.all.len()
            && let Some((here, there)) = fact.difference()
        {
            differ.push(format!(
                "{} {} there, {} here",
                need.command,
                quote(there),
                quote(here)
            ));
        }
        facts.versions.push(fact);
    }
    if !differ.is_empty() {
        return Err(CommandError::Refusal(format!(
            "tests need the same version of {}",
            differ.join("; ")
        )));
    }
    Ok(facts)
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct CommandRoute {
    pub globs: Vec<String>,
    pub text: Option<String>,
    pub provisional: bool,
}

fn unique(names: &mut Vec<String>, name: String) {
    if !names.contains(&name) {
        names.push(name);
    }
}

pub fn command_route(
    required: &CommandNeeds,
    there: Option<&CommandsThere>,
    target: &str,
) -> CommandRoute {
    let Some(facts) = there else {
        return CommandRoute {
            globs: required.files.iter().map(|(g, _)| g.clone()).collect(),
            text: None,
            provisional: !required.files.is_empty(),
        };
    };
    let mut globs = Vec::new();
    let mut lacking = Vec::new();
    let mut unchecked = Vec::new();
    let mut fixes = HashSet::new();
    let groups = std::iter::once(("**", &required.all))
        .chain(required.files.iter().map(|(g, n)| (g.as_str(), n)));
    for (glob, needs) in groups {
        let files = if glob == "**" {
            "every test file"
        } else {
            glob
        };
        let mut missing = Vec::new();
        let mut unmeasured = Vec::new();
        let mut differing = Vec::new();
        let mut seen = HashSet::new();
        for need in needs {
            let name = &need.command;
            if !facts.checked.contains(name) {
                unique(&mut unmeasured, name.clone());
            } else if facts.missing.contains(name) {
                unique(&mut missing, name.clone());
                fixes.insert(name);
            } else if let Some(arg) = &need.version {
                let Some(fact) = facts.version_fact(need) else {
                    unique(&mut unmeasured, format!("{name} {arg}"));
                    continue;
                };
                if let Some((here, there)) = fact.difference()
                    && seen.insert(name)
                {
                    fixes.insert(name);
                    differing.push(format!(
                        "{target} has {name} {}, this machine {}, for {files}",
                        quote(there),
                        quote(here)
                    ));
                }
            }
        }
        if missing.is_empty() && differing.is_empty() && unmeasured.is_empty() {
            continue;
        }
        globs.push(glob.to_owned());
        if !missing.is_empty() {
            lacking.push(format!("{target} lacks {} for {files}", missing.join(", ")));
        }
        lacking.extend(differing);
        if !unmeasured.is_empty() {
            unchecked.push(format!(
                "{} not yet looked for on {target} for {files}",
                unmeasured.join(", ")
            ));
        }
    }
    let mut parts = vec![];
    if !lacking.is_empty() {
        let it = if fixes.len() == 1 { "it" } else { "them" };
        parts.push(format!(
            "{}; these files run here; add {it} to remote.setup",
            lacking.join("; ")
        ));
    }
    if !unchecked.is_empty() {
        parts.push(format!(
            "{}; these files run here until it connects again",
            unchecked.join("; ")
        ));
    }
    CommandRoute {
        globs,
        text: (!parts.is_empty()).then(|| parts.join("; ")),
        provisional: !unchecked.is_empty(),
    }
}

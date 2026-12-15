//! Decode the existing worker's messages. A broken response is never a clean file.
use super::*;
use crate::core::{EslintMessage, eslint_findings};

fn strings(v: &Value) -> Option<Vec<String>> {
    v.as_array()?
        .iter()
        .map(|s| Some(s.as_str()?.to_owned()))
        .collect()
}
pub(super) fn declaration(answer: &Value) -> Option<LintDeclaration> {
    let d = &answer["declaration"];
    if d["tool"] != "eslint" || d["providerVersion"].as_i64() != Some(PROVIDER_VERSION) {
        return None;
    }
    Some(LintDeclaration {
        tool: LintTool::Eslint,
        tool_version: d["toolVersion"].as_str()?.into(),
        provider_version: PROVIDER_VERSION,
        config_files: strings(&d["configFiles"])?,
    })
}
fn merge<T>(
    whole: &mut BTreeMap<String, T>,
    delta: &Value,
    read: impl Fn(&Value) -> Option<T>,
) -> Option<()> {
    for row in delta.as_array()? {
        let path = row[0].as_str()?;
        if row[1].is_null() {
            whole.remove(path);
        } else {
            whole.insert(path.into(), read(&row[1])?);
        }
    }
    Some(())
}
pub(super) fn answered(env: &mut LintEnvironment, answer: &Value) -> Option<()> {
    let e = &answer["env"];
    env.closure = strings(&e["closure"])?;
    env.packages = strings(&e["packages"])?;
    env.program = strings(&e["program"])?;
    env.env = e["env"]
        .as_object()?
        .iter()
        .map(|(k, v)| Some((k.as_str()?.into(), v.as_str()?.into())))
        .collect::<Option<_>>()?;
    let delta = &answer["delta"];
    merge(&mut env.held, &delta["held"], |v| {
        Some(LintHeld {
            typescript: v["typescript"].as_str().map(str::to_owned),
            others: strings(&v["others"])?,
            unobserved: v["unobserved"].as_bool() == Some(true),
        })
    })?;
    merge(&mut env.walked, &delta["walked"], |v| {
        Some(v.as_str()?.to_owned())
    })?;
    merge(&mut env.lookups, &delta["lookups"], |v| {
        Some(v.as_str()?.to_owned())
    })
}
pub(super) fn inputs(answer: &Value) -> Option<BTreeMap<String, LintFileInputs>> {
    if answer["type"] != "inputs" {
        return None;
    }
    answer["inputs"]
        .as_array()?
        .iter()
        .map(|row| {
            Some((
                row[0].as_str()?.into(),
                LintFileInputs {
                    config: row[1]["config"].as_str()?.into(),
                    whole_program: row[1]["wholeProgram"].as_bool()?,
                },
            ))
        })
        .collect()
}
pub(super) fn file(f: &LintFile) -> Value {
    if let Some(blob) = &f.blob {
        object! {"path"=>&f.path,"text"=>&f.text,"blob"=>blob}
    } else {
        object! {"path"=>&f.path,"text"=>&f.text}
    }
}
fn message(v: &Value) -> Option<EslintMessage> {
    let pos = |name: &str| v[name].as_i64().and_then(|n| n.try_into().ok());
    Some(EslintMessage {
        rule_id: v["ruleId"].as_str().map(str::to_owned),
        severity: v["severity"].as_i64()?.try_into().ok()?,
        message: v["message"].as_str()?.into(),
        line: pos("line"),
        column: pos("column"),
    })
}
pub(super) fn results(
    answer: &Value,
    files: &[LintFile],
) -> Option<BTreeMap<String, LintFileResult>> {
    if answer["type"] != "linted" {
        return None;
    }
    let texts: BTreeMap<_, _> = files.iter().map(|f| (f.path.as_str(), &f.text)).collect();
    answer["results"]
        .as_array()?
        .iter()
        .map(|row| {
            let path = row[0].as_str()?;
            let result = if let Some(reason) = row[1]["unknown"].as_str() {
                LintFileResult::Unknown {
                    unknown: reason.into(),
                    timed_out: false,
                }
            } else {
                let messages = row[1]["messages"]
                    .as_array()?
                    .iter()
                    .map(message)
                    .collect::<Option<Vec<_>>>()?;
                LintFileResult::Findings(eslint_findings(&messages, texts.get(path)?))
            };
            Some((path.into(), result))
        })
        .collect()
}

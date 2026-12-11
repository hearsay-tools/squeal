//! Spec 027 D4: the `containers` leaf (`src/core/daemon/policy-containers.ts`); a bad target is
//! one problem and is left out. `settleContainers` is in [`crate::settle`].

use squeal_json::{JsString, Object, Value, array};

use crate::merge::Verdict;
use crate::projects::{inside_root_field, variables};
use crate::remote::{assign, command_name};
use crate::text::{has_control, is_space, js, record, stringify, units};

/// `dockerToken(value)`: one argument to Docker: no space or control character, no leading `-`.
fn docker_token(value: &Value) -> bool {
    value.as_js_str().is_some_and(|text| {
        let units = units(text);
        units
            .first()
            .is_some_and(|&first| first != b'-' as u16 && !is_space(first))
            && !units.iter().any(|&u| is_space(u))
            && !has_control(text)
    })
}

fn workdir(value: &Value) -> bool {
    value
        .as_js_str()
        .is_some_and(|path| units(path).first() == Some(&(b'/' as u16)) && !has_control(path))
}

/// D4: a repository-relative path, never absolute and never above the root.
fn repository_path(value: &Value) -> bool {
    value.as_js_str().is_some_and(|path| {
        !path.is_empty()
            && units(path).first() != Some(&(b'\\' as u16))
            && matches!(inside_root_field(Some(value)), Verdict::Fits)
    })
}

/// What one field of a target expects, or `None` when the value fits.
fn field(key: &str, value: &Value) -> Option<String> {
    let token = |what: &str| format!("{what} with no space, control character or leading \"-\"");
    let list = |what: &str, each: fn(&Value) -> bool| {
        let ok = value.as_array().is_some_and(|items| items.iter().all(each));
        (!ok).then(|| format!("an array of {what}"))
    };
    match key {
        "image" => (!docker_token(value)).then(|| token("an image name")),
        "network" => (!docker_token(value)).then(|| token("a network name")),
        "workdir" => (!workdir(value)).then(|| "an absolute POSIX path such as /app".to_owned()),
        "keyMode" => {
            let ok = value == &"build-content" || value == &"image-id";
            (!ok).then(|| "\"build-content\" or \"image-id\"".to_owned())
        }
        "dockerfileInputs" => list("repository-relative paths", repository_path),
        "dependencyServices" => list("service names", docker_token),
        "env" => match variables(Some(value)) {
            Verdict::Fits => None,
            _ => Some("an object from variable name to string".to_owned()),
        },
        _ => None,
    }
}

const FIELDS: [&str; 7] = [
    "image",
    "network",
    "workdir",
    "keyMode",
    "dockerfileInputs",
    "dependencyServices",
    "env",
];

/// Why `entry` is not a target.
fn target_problem(entry: &Value) -> Option<JsString> {
    let Some(target) = entry.as_object() else {
        return Some(js!("must be an object, got ", stringify(entry)));
    };
    if let Some((key, _)) = target
        .iter()
        .find(|(key, _)| !FIELDS.iter().any(|f| key == f))
    {
        return Some(js!("has unknown key \"", key, "\""));
    }
    if target.get("image").is_none() {
        return Some("has no \"image\"".into());
    }
    FIELDS.iter().find_map(|key| {
        let given = target.get(key)?;
        let expected = field(key, given)?;
        Some(js!(
            "\"",
            *key,
            "\" must be ",
            expected,
            ", got ",
            stringify(given)
        ))
    })
}

/// The `containers` rule: from a target name to a target; a bad name or target is left out.
pub(crate) fn container_targets(value: &Value) -> Verdict {
    let Some(targets) = record(Some(value)) else {
        return Verdict::Expected("an object from target name to a container target".to_owned());
    };
    let (mut kept, mut problems) = (Object::new(), Vec::new());
    for (name, entry) in targets.iter() {
        let problem = if command_name(name) {
            target_problem(entry)
        } else {
            Some(
                "has a name with a space, \"/\", \"\\\", control character or leading \"-\"".into(),
            )
        };
        match problem {
            None => {
                let mut target = Object::new();
                target.insert("keyMode", "build-content");
                target.insert("dockerfileInputs", array![]);
                target.insert("dependencyServices", array![]);
                target.insert("env", Object::new());
                for (key, value) in entry.as_object().into_iter().flat_map(Object::iter) {
                    target.insert(key, value.clone());
                }
                assign(&mut kept, name, Value::Object(target));
            }
            Some(problem) => problems.push(js!(
                "\"containers.",
                name,
                "\" ",
                problem,
                "; it is left out"
            )),
        }
    }
    Verdict::Kept(Value::Object(kept), problems)
}

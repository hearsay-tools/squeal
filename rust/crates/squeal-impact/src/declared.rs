//! Match once per glob. Negatives remove paths only from earlier rules of
//! the same entry; removing a positive rule never resurrects those paths.
use crate::{
    items,
    model::{Id, Paths},
};
use squeal_json::{JsString, Value};
use squeal_policy::InputMatcher;
use std::collections::{HashMap, HashSet};

fn matches(matcher: &InputMatcher, path: &JsString) -> bool {
    matcher.matches_units(&path.units().collect::<Vec<_>>())
}

fn negative(glob: &JsString) -> bool {
    glob.units().next() == Some(b'!' as u16)
}

pub struct Rule {
    pub input: JsString,
    pub tests: Option<JsString>,
    pub indexes: HashSet<usize>,
    pub paths: Vec<Id>,
}
#[derive(Default)]
pub struct Rules {
    pub list: Vec<Rule>,
    by_path: HashMap<Id, Vec<usize>>,
}
impl Rules {
    pub fn build(inputs: &Value, paths: &Paths, present: &[Id], suite: &[Id]) -> Self {
        let mut rules = Self::default();
        let entries = match inputs.as_object() {
            Some(map) => map.iter().map(|(key, value)| (Some(key), value)).collect(),
            None => vec![(None, inputs)],
        };
        let mut matched = HashMap::<&JsString, HashSet<Id>>::new();
        for (tests, globs) in entries {
            let selector = InputMatcher::new(tests).expect("settled test glob");
            let indexes: HashSet<_> = suite
                .iter()
                .enumerate()
                .filter(|(_, p)| tests.is_none() || matches(&selector, paths.name(**p)))
                .map(|(i, _)| i)
                .collect();
            let globs: Vec<_> = items(globs).iter().filter_map(Value::as_js_str).collect();
            for &g in &globs {
                matched.entry(g).or_insert_with(|| {
                    let pattern = if negative(g) {
                        g.slice(1, g.len_utf16())
                    } else {
                        g.clone()
                    };
                    let matcher = InputMatcher::new([&pattern]).expect("settled input glob");
                    present
                        .iter()
                        .copied()
                        .filter(|&p| matches(&matcher, paths.name(p)))
                        .collect()
                });
            }
            for (at, &input) in globs.iter().enumerate() {
                if negative(input) {
                    continue;
                }
                let negatives: Vec<_> = globs[at + 1..]
                    .iter()
                    .filter(|g| negative(g))
                    .map(|g| &matched[g])
                    .collect();
                let mut kept = vec![];
                for &p in present {
                    if matched[input].contains(&p) && !negatives.iter().any(|set| set.contains(&p))
                    {
                        rules.by_path.entry(p).or_default().push(rules.list.len());
                        kept.push(p);
                    }
                }
                rules.list.push(Rule {
                    input: input.into(),
                    tests: tests.cloned(),
                    indexes: indexes.clone(),
                    paths: kept,
                });
            }
        }
        rules
    }
    pub fn applies(&self, i: usize, p: Id, removed: &[JsString]) -> bool {
        self.by_path.get(&p).into_iter().flatten().any(|&r| {
            let rule = &self.list[r];
            rule.indexes.contains(&i) && !removed.contains(&rule.input)
        })
    }
    pub fn paths_for(&self, i: usize) -> impl Iterator<Item = Id> + '_ {
        self.list
            .iter()
            .filter(move |r| r.indexes.contains(&i))
            .flat_map(|r| r.paths.iter().copied())
    }
}

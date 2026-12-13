use super::super::{Budget, Registration, own};
use super::{Complexity, Data, Read, Record, Result, State, json, list, number, plural};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind {
    Fail,
    Pass,
    Removed,
    Edited,
    Retry,
}
pub(super) struct Entry<'a> {
    pub state: &'a State,
    pub kind: Kind,
}
impl Entry<'_> {
    pub fn still(&self) -> bool {
        self.kind >= Kind::Edited
    }
}

impl Data<'_> {
    pub fn delta(&self, read: Read<'_>, seeded: i64, next: &mut Record) -> Result<Vec<Entry<'_>>> {
        let pulled = json(self.db, &format!("pulled:{}", self.wt))?;
        let pulls: HashMap<_, _> = pulled
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| Some((p[0].as_str()?, p[1].as_i64()?)))
            .collect();
        let mut entries = Vec::new();
        for s in &self.states {
            let key = s.slot();
            let prior = next.views.get(&key);
            let after = prior.map_or(seeded, |v| seeded.max(v.at));
            let by_git = prior.is_some_and(|v| v.told == "count")
                && pulls.get(s.path.as_str()).is_some_and(|&n| n <= s.revision);
            let own = read.own(s.revision);
            let last = s.kind.as_deref();
            match s.outcome.as_deref() {
                Some("fail") => {
                    if let Some(v) = prior
                        && v.threshold == s.threshold
                    {
                        if v.told != "still"
                            && let (Some(rev), Some(at)) = (s.edit, s.edited_at)
                            && read.own(rev)
                            && at > after
                        {
                            let kind = if v.told == "count" {
                                Kind::Edited
                            } else {
                                Kind::Retry
                            };
                            entries.push(Entry { state: s, kind });
                            next.views.insert(key, s.view(at.max(read.at)));
                        }
                    } else {
                        if prior.is_none()
                            && own
                            && s.at > after
                            && matches!(last, Some("pass-to-fail" | "first-seen-fail"))
                        {
                            entries.push(Entry {
                                state: s,
                                kind: Kind::Fail,
                            });
                        }
                        next.views
                            .insert(key, s.view(read.at.max(s.at).max(s.edited_at.unwrap_or(0))));
                    }
                }
                Some("pass") | None => {
                    let Some(v) = next.views.remove(&key) else {
                        continue;
                    };
                    if !own || by_git {
                        continue;
                    }
                    if s.outcome.is_none() && last == Some("removed") && s.at > v.at {
                        entries.push(Entry {
                            state: s,
                            kind: Kind::Removed,
                        });
                    }
                    if s.outcome.is_some() && last == Some("fail-to-pass") && s.at > after {
                        entries.push(Entry {
                            state: s,
                            kind: Kind::Pass,
                        });
                    }
                }
                _ => {} // Pending and unknown preserve the view.
            }
        }
        entries.sort_by_key(|e| if e.still() { Kind::Edited } else { e.kind });
        for e in entries.iter().take(5) {
            if let Some(v) = next.views.get_mut(&e.state.slot()) {
                v.told = if e.still() { "still" } else { "full" }.into();
            }
        }
        Ok(entries)
    }

    pub fn blocking(&self, read: Read<'_>, policy: Complexity) -> Result<Option<String>> {
        if !read.blocking || read.since.is_none() {
            return Ok(None);
        }
        let crossings = self.crossings(read.since, &mut Budget::ordinary())?;
        Ok(reason(&crossings, read.since, policy, read.command))
    }

    // Before registration the precise gap bound does not exist. Keep all
    // candidates, in delivery order, until Main has taken up the real session.
    pub(super) fn crossings(
        &self,
        bound: Option<&Registration>,
        budget: &mut Budget,
    ) -> Result<Vec<Crossing>> {
        let mut out = vec![];
        let mut lines = HashMap::new();
        for s in &self.states {
            if !s.failing()
                || s.to.as_deref() != Some("fail")
                || bound.is_some_and(|r| !own(r, s.revision))
            {
                continue;
            }
            let line = match lines.entry(s.id) {
                std::collections::hash_map::Entry::Occupied(e) => *e.get(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    *e.insert(self.counted_with(s, budget)?["range"]["startLine"].as_i64())
                }
            };
            out.push(Crossing {
                id: s.id,
                revision: s.revision,
                name: s.name_at(line),
                measure: s.measure.clone(),
                threshold: s.threshold,
            });
        }
        Ok(out)
    }
}

pub(in crate::surfaces) struct Crossing {
    id: i64,
    revision: i64,
    name: String,
    measure: String,
    threshold: Option<f64>,
}

pub(in crate::surfaces) fn reason(
    crossings: &[Crossing],
    bound: Option<&Registration>,
    policy: Complexity,
    command: &str,
) -> Option<String> {
    let bound = bound?;
    let mut functions: Vec<(String, Vec<String>)> = Vec::new();
    let mut positions = HashMap::new();
    let mut coverage = false;
    for s in crossings.iter().filter(|s| own(bound, s.revision)) {
        let i = *positions.entry(s.id).or_insert(functions.len());
        if i == functions.len() {
            functions.push((s.name.clone(), Vec::new()));
        }
        coverage |= s.measure != "complexity";
        let threshold = s.threshold.map(number).unwrap_or_else(|| "null".into());
        functions[i].1.push(match s.measure.as_str() {
            "uncovered" => "untested".into(),
            "crap" => format!("over CRAP {threshold}"),
            _ => format!("over complexity {threshold}"),
        });
    }
    if functions.is_empty() {
        return None;
    }
    let names = functions
        .into_iter()
        .map(|(name, words)| {
            if coverage {
                format!("{name} {}", words.join(" and "))
            } else {
                name
            }
        })
        .collect::<Vec<_>>();
    let what = if coverage {
        "went to fail".into()
    } else {
        format!("went over the complexity threshold {}", policy.threshold)
    };
    Some(format!(
        "Squeal policy complexity.blocking is on and {} {what} since this session started: {}. `{} code --changed` lists them.",
        plural(names.len(), "function"),
        list(&names, 5),
        command
    ))
}

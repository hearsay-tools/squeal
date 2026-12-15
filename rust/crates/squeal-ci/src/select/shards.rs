//! D38. Durations come from the newest file result, not necessarily the export
//! which proved the file unchanged. Only the newest sample per project feeds p75.
use super::{Project, Selected, args::Shards, items, text};
use squeal_json::{Value, object};
use squeal_keys::js::compare_utf16;
use std::collections::HashMap;

fn number(x: &Value) -> f64 {
    match x {
        Value::Real(v) => *v,
        Value::Int(i) => *i as f64,
        _ => 0.0,
    }
}

#[derive(Default)]
pub(super) struct Estimates<'a> {
    files: HashMap<(&'a str, &'a str), f64>,
    p75: HashMap<&'a str, f64>,
}
impl<'a> Estimates<'a> {
    pub fn new(mut bundles: Vec<&'a Value>) -> Self {
        let mut this = Self::default();
        let created = |b: &Value| number(&b["header"]["createdAt"]);
        bundles.sort_by(|a, b| created(b).total_cmp(&created(a)));
        for b in bundles {
            let mut sample: HashMap<&str, Vec<f64>> = HashMap::new();
            for f in items(&b["results"]).iter().filter(|x| x["kind"] == "file") {
                let project = text(&f["project"]);
                let ms = number(&f["durationMs"]);
                this.files
                    .entry((project, text(&f["testPath"])))
                    .or_insert(ms);
                sample.entry(project).or_default().push(ms);
            }
            for (p, mut times) in sample {
                this.p75.entry(p).or_insert_with(|| {
                    times.sort_by(f64::total_cmp);
                    times[(times.len() * 3).div_ceil(4) - 1]
                });
            }
        }
        this
    }
    pub fn select(&self, project: &str, path: String, reason: &str) -> Selected {
        let recorded = self.files.get(&(project, &path));
        let known = recorded.is_some();
        let ms = recorded
            .or_else(|| self.p75.get(project))
            .copied()
            .unwrap_or(1000.0);
        Selected {
            path,
            reason: reason.into(),
            ms,
            known,
        }
    }
}

impl Shards {
    fn count(self, full: bool, selected: usize, total: f64) -> usize {
        match self {
            Self::Fixed(n) => n,
            Self::Dynamic { max, .. } if full => max,
            _ if !full && selected == 0 => 0,
            Self::None => 1,
            Self::Dynamic { max, seconds } => {
                ((total / (seconds * 1000.0)).ceil() as usize).clamp(1, max)
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Bin {
    ms: f64,
    pub files: Vec<(String, String)>,
}
impl Bin {
    pub fn json(&self, index: usize, count: usize) -> Value {
        let files = self
            .files
            .iter()
            .map(|(p, path)| object! {"project"=>p,"path"=>path})
            .collect::<Vec<_>>();
        object! {"index"=>index as i64,"count"=>count as i64,"estimatedMs"=>self.ms,"files"=>files}
    }
}

pub(super) fn pack(projects: &[Project], shards: Shards, full: bool) -> Vec<Bin> {
    let mut order = projects
        .iter()
        .flat_map(|p| p.selected.iter().map(|f| (&p.name, f)))
        .collect::<Vec<_>>();
    let count = shards.count(full, order.len(), order.iter().map(|(_, f)| f.ms).sum());
    order.sort_by(|(p, a), (q, b)| {
        b.ms.total_cmp(&a.ms)
            .then_with(|| compare_utf16(p, q))
            .then_with(|| compare_utf16(&a.path, &b.path))
    });
    let mut bins: Vec<Bin> = (0..count).map(|_| Bin::default()).collect();
    for (p, f) in order {
        if let Some(bin) = bins.iter_mut().min_by(|a, b| a.ms.total_cmp(&b.ms)) {
            bin.ms += f.ms;
            bin.files.push((p.clone(), f.path.clone()));
        }
    }
    for bin in &mut bins {
        bin.files
            .sort_by(|(p, a), (q, b)| compare_utf16(p, q).then_with(|| compare_utf16(a, b)));
    }
    bins
}

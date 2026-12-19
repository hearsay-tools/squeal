//! 020 D17.1: only the files still to run, grouped by adapter and granted width.
use super::{list, runner::Runner, set};
use squeal_json::{Value, object};
use squeal_presence::host::host_load;
use std::collections::{BTreeMap, HashMap};

type Groups = BTreeMap<(usize, i64), Vec<Option<f64>>>;

#[derive(Default)]
pub(super) struct Estimates {
    // Distinct node:test entries run separate groups even at equal widths.
    groups: HashMap<&'static str, Groups>,
}
impl Estimates {
    pub fn add(&mut self, r: &Runner, entry: usize, project: &str, seconds: Option<f64>) {
        let width = if r.name == "node-test" {
            r.policy["runner"]["tierSize"].as_i64().unwrap_or(1)
        } else {
            let grant = std::thread::available_parallelism().map_or(1, |n| n.get() as i64 - 1);
            let widths = &r.host.values().widths;
            list(&widths["projects"])
                .iter()
                .find(|p| p["project"] == project)
                .map_or(grant, |p| {
                    grant
                        .max(p["floor"].as_i64().unwrap_or(1))
                        .min(p["ceiling"].as_i64().unwrap_or(i64::MAX))
                })
        }
        .max(1);
        self.groups
            .entry(r.name)
            .or_default()
            .entry((entry, width))
            .or_default()
            .push(seconds);
    }
    pub fn finish(self) -> HashMap<&'static str, Value> {
        let load = host_load();
        let per_cpu = (100. * load.one_minute.unwrap_or(0.) / load.cpus as f64).round() / 100.;
        self.groups
            .into_iter()
            .map(|(runner, groups)| (runner, estimate(groups, per_cpu)))
            .collect()
    }
}

fn estimate(groups: Groups, per_cpu: f64) -> Value {
    let files: usize = groups.values().map(Vec::len).sum();
    let width = groups.keys().map(|(_, width)| *width).max().unwrap_or(1);
    let mut stored = groups
        .values()
        .flatten()
        .flatten()
        .copied()
        .collect::<Vec<_>>();
    let known = stored.len();
    let mut estimate = object! {
        "seconds" => Value::Null, "files" => files as i64,
        "known" => known as i64, "width" => width
    };
    if known == 0 {
        return estimate;
    }
    stored.sort_by(f64::total_cmp);
    let median = (stored[(known - 1) / 2] + stored[known / 2]) / 2.;
    let mut total = 0.;
    for ((_, w), times) in groups {
        let mut sum = 0.;
        let mut longest = 0_f64;
        for time in times {
            let s = time.unwrap_or(median);
            sum += s;
            longest = longest.max(s);
        }
        total += longest.max(sum / w as f64);
    }
    let mut seconds = total.ceil();
    if per_cpu > 1. {
        set(
            &mut estimate,
            "load",
            object! {"perCpu" => per_cpu, "unscaled" => seconds as i64},
        );
        seconds = (seconds * per_cpu).ceil();
    }
    set(&mut estimate, "seconds", seconds as i64);
    estimate
}

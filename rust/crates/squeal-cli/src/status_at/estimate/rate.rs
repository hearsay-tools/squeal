use super::*;

#[derive(Default)]
pub(super) struct Group {
    pub name: String,
    pub times: Vec<Option<f64>>,
    pub cap: Option<usize>,
    pub workers: usize,
    pub shared: Vec<Option<f64>>,
    pub done: usize,
}

const LEAST: usize = 10;
impl Group {
    fn width(&self, pool: usize) -> usize {
        (pool / self.workers.max(1))
            .min(self.cap.unwrap_or(pool))
            .max(1)
    }
}

// The two sides share a maxParallel slot, but have separate pool shares.
fn grouped(groups: &[Group], width: usize) -> f64 {
    let mut times: Vec<_> = groups
        .iter()
        .flat_map(|g| g.times.iter().chain(&g.shared).copied().flatten())
        .collect();
    let n = times.len();
    times.sort_by(f64::total_cmp);
    let median = (times[n / 2] + times[(n - 1) / 2]) / 2.;
    let sum = |list: &[Option<f64>]| list.iter().map(|t| t.unwrap_or(median)).sum::<f64>();
    let mut pool = 0.;
    let mut slowest = 0_f64;
    for g in groups {
        let own = sum(&g.times);
        pool += own * g.workers as f64;
        let longest = g
            .times
            .iter()
            .map(|s| s.unwrap_or(median))
            .fold(0., f64::max);
        slowest = slowest.max(longest).max(own / g.width(width) as f64);
        if let Some(cap) = g.cap
            && !g.shared.is_empty()
        {
            slowest = slowest.max((own + sum(&g.shared)) / cap.max(1) as f64);
        }
    }
    slowest.max(pool / width as f64)
}

pub(super) fn measured(
    done: usize,
    ms: i64,
    files: usize,
    longest: f64,
    factor: f64,
) -> Option<i64> {
    (done >= LEAST && ms > 0).then(|| {
        (files as f64 * ms as f64 / 1000. / done as f64)
            .max(longest * factor)
            .ceil() as i64
    })
}

// Split by group only when this queue call actually measured completions.
// A join never inherits a rate from a previous call.
pub(super) fn estimate(
    groups: &[Group],
    width: usize,
    factor: Option<f64>,
    measurement: Option<(usize, i64)>,
    unknown: bool,
) -> Value {
    let files = groups.iter().map(|g| g.times.len()).sum::<usize>();
    if files == 0 {
        return Value::Null;
    }
    let wide = width.min(
        groups
            .iter()
            .map(|g| g.times.len().min(g.width(width)))
            .sum(),
    );
    let times = groups
        .iter()
        .flat_map(|g| g.times.iter().copied().flatten());
    let known = times.clone().count();
    let mut v = object! {"files"=>files as i64,"width"=>wide as i64};
    let measurement = measurement.filter(|&(n, ms)| n > 0 && ms > 0);
    let split = measurement.is_some() && !unknown;
    if split {
        set(&mut v, "known", known as i64);
        if groups.len() > 1 {
            let parts: Vec<_> = groups
                .iter()
                .map(|g| {
                    let one = estimate(std::slice::from_ref(g), width, factor, measurement, false);
                    let mut part=object! {"group"=>&g.name};
                    for key in ["files","width","known","seconds","basis","rate","load"] {
                        if let Some(value)=one.get(key) {set(&mut part,key,value.clone());}
                    }
                    if one["rate"].is_null() {
                        let (done, ms)=measurement.unwrap();
                        set(&mut part,"elsewhere",object! {"done"=>done as i64,"own"=>g.done as i64,"seconds"=>(ms+500)/1000});
                    }
                    part
                })
                .collect();
            let longest = parts
                .iter()
                .try_fold(0, |a: i64, p| Some(a.max(p["seconds"].as_i64()?)));
            set(&mut v, "seconds", longest);
            set(&mut v, "basis", "groups");
            set(&mut v, "groups", parts);
            return v;
        }
    }
    let mut elsewhere = None;
    let mut name = None;
    let mut rate = None;
    if let Some((done, ms)) = measurement {
        let own = if unknown { done } else { groups[0].done };
        let seconds = (ms + 500) / 1000;
        if own != done {
            name = Some(&groups[0].name);
        }
        if let Some(n) = measured(
            own,
            ms,
            files,
            times.fold(0., f64::max),
            factor.unwrap_or(1.),
        ) {
            set(&mut v, "seconds", n);
            rate = Some(object! {"done"=>own as i64,"seconds"=>seconds});
        } else if own != done {
            elsewhere = Some(object! {"done"=>done as i64,"own"=>own as i64,"seconds"=>seconds});
        }
    }
    let enough = known * 5 >= files && (known >= LEAST || known * 2 >= files);
    let basis = if rate.is_some() {
        "measured"
    } else if !enough {
        set(&mut v, "seconds", Value::Null);
        "unknown"
    } else if known * 2 < files {
        "guess"
    } else {
        "durations"
    };
    let time = (enough && rate.is_none())
        .then(|| (grouped(groups, width).ceil() * factor.unwrap_or(1.)).ceil() as i64);
    // TS emits seconds before basis for a measured call, after known otherwise.
    if split && let Some(n) = time {
        set(&mut v, "seconds", n);
    }
    set(&mut v, "basis", basis);
    set(&mut v, "known", known as i64);
    if let Some(r) = rate {
        set(&mut v, "rate", r);
    }
    if unknown {
        set(&mut v, "limits", "unknown");
    }
    if let Some(n) = time {
        if !split {
            set(&mut v, "seconds", n);
        }
        if let Some(f) = factor {
            set(&mut v, "load", f);
        }
    }
    if let Some(e) = elsewhere {
        set(&mut v, "elsewhere", e);
    }
    if let Some(name) = name {
        set(&mut v, "group", name);
    }
    v
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rounds_group_seconds_before_scaling_load() {
        let groups = [Group {
            workers: 1,
            times: vec![Some(0.1)],
            ..Default::default()
        }];
        let load = super::super::factor(Some(10.08), 8);
        assert_eq!(super::super::factor(Some(8.01), 8), None);
        let v = estimate(&groups, 1, load, None, false);
        assert_eq!(v["seconds"], 2);
        assert_eq!(v["load"], Value::Real(1.26));
    }
    #[test]
    fn shared_slot_and_workers_limit_time_and_width() {
        let groups = [Group {
            workers: 2,
            cap: Some(2),
            times: vec![Some(4.); 3],
            shared: vec![Some(18.)],
            ..Default::default()
        }];
        let v = estimate(&groups, 3, None, None, false);
        assert_eq!(v["width"], 1);
        assert_eq!(v["seconds"], 15);
    }
    #[test]
    fn measured_only_in_this_group_and_at_least_the_longest_file() {
        let groups = [Group {
            workers: 1,
            times: vec![Some(8.)],
            done: 10,
            ..Default::default()
        }];
        let v = estimate(&groups, 1, Some(1.5), Some((10, 20_000)), false);
        assert_eq!(v["basis"], "measured");
        assert_eq!(v["seconds"], 12);
        assert_eq!(v["rate"]["done"], 10);
        let other = [Group {
            name: "browser".into(),
            workers: 1,
            times: vec![None],
            ..Default::default()
        }];
        let v = estimate(&other, 1, None, Some((14, 98_000)), false);
        assert_eq!(v["basis"], "unknown");
        assert_eq!(v["elsewhere"]["done"], 14);
        let [first] = groups;
        let [second] = other;
        let mixed = estimate(&[first, second], 2, None, Some((10, 20_000)), false);
        assert_eq!(mixed["basis"], "groups");
        assert!(mixed["seconds"].is_null());
        assert_eq!(mixed["groups"][0]["seconds"], 8);
        assert_eq!(mixed["groups"][1]["elsewhere"]["own"], 0);
    }
}

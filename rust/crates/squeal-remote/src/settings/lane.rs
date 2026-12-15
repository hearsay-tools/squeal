use super::*;
use crate::provider::PROVIDERS;

const ENTRY_KEYS: &[&str] = &[
    "provider",
    "providerConfig",
    "target",
    "runner",
    "runners",
    "lanes",
    "start",
    "planning",
    "coverage",
    "environmentMode",
    "listWhenDormant",
    "idleSleepMinutes",
    "deleteUnusedHours",
    "keep",
    "keepHours",
    "diskCheck",
    "whenLost",
    "node",
    "cache",
];

pub fn disk_check_defaults(provider: &str) -> DiskCheck {
    provider_of(provider)
        .map(ProviderTraits::disk_check_defaults)
        .unwrap_or(DiskCheck {
            enabled: true,
            max_write_ms: 10.,
            on_slow_disk: OnSlowDisk::Warn,
        })
}

fn disk_check(c: &Object, p: &ProviderTraits) -> Result<DiskCheck, String> {
    let mut check = p.disk_check_defaults();
    let Some(value) = c.get("diskCheck") else {
        return Ok(check);
    };
    let disk = value.as_object().ok_or("\"diskCheck\" must be an object")?;
    known(disk, &["enabled", "maxWriteMs", "onSlowDisk"])
        .map_err(|why| format!("\"diskCheck\" {why}"))?;
    if let Some(v) = disk.get("enabled") {
        check.enabled = v
            .as_bool()
            .ok_or("\"diskCheck.enabled\" must be true or false")?;
    }
    if let Some(v) = disk.get("maxWriteMs") {
        check.max_write_ms = number(v)
            .filter(|n| *n > 0.)
            .ok_or("\"diskCheck.maxWriteMs\" must be a positive number")?;
    }
    if let Some(v) = disk.get("onSlowDisk") {
        check.on_slow_disk = v
            .as_str()
            .and_then(OnSlowDisk::parse)
            .ok_or(r#""diskCheck.onSlowDisk" must be "warn" or "refuse""#)?;
    }
    Ok(check)
}

fn machine(c: &Object) -> Result<(&'static ProviderTraits, Object), String> {
    let kind = c
        .get("provider")
        .filter(|v| !v.is_null())
        .map_or(Some("ssh"), Value::as_str);
    let p = kind.and_then(provider_of).ok_or_else(|| {
        format!(
            "\"provider\" must be one of \"{}\"",
            PROVIDERS
                .iter()
                .map(|p| p.kind)
                .collect::<Vec<_>>()
                .join("\", \"")
        )
    })?;
    if c.get("target").is_some() && p.kind != "ssh" {
        return Err(
            r#""target" applies to provider "ssh" only; name the machine in "providerConfig""#
                .into(),
        );
    }
    let mut config = Object::new();
    for (key, default) in [("node", "node"), ("cache", ".squeal-remote")] {
        config.insert(
            key,
            c.get(key)
                .filter(|v| !v.is_null())
                .cloned()
                .unwrap_or_else(|| default.into()),
        );
    }
    if let Some(target) = c.get("target") {
        config.insert("target", target.clone());
    }
    if let Some(value) = c.get("providerConfig") {
        for (k, v) in value
            .as_object()
            .ok_or("\"providerConfig\" must be an object")?
            .iter()
        {
            config.insert(k, v.clone());
        }
    }
    (p.validate)(&config)?;
    Ok((p, config))
}

fn set<T: Copy>(
    value: Option<&Value>,
    key: &str,
    all: &[T],
    name: fn(T) -> &'static str,
) -> Result<Vec<T>, String> {
    let Some(value) = value.filter(|v| !v.is_null()) else {
        return Ok(vec![all[0]]);
    };
    if value == &"all" {
        return Ok(all.to_vec());
    }
    value
        .as_array()
        .filter(|a| !a.is_empty())
        .and_then(|a| {
            a.iter()
                .map(|v| all.iter().copied().find(|t| v == &name(*t)))
                .collect()
        })
        .ok_or_else(|| {
            format!(
                r#""{key}" must be "all" or some of "{}""#,
                all.iter()
                    .copied()
                    .map(name)
                    .collect::<Vec<_>>()
                    .join("\", \"")
            )
        })
}

pub(crate) fn start(c: &Object) -> Result<Option<LaneStart>, String> {
    c.get("start")
        .map(|v| {
            v.as_str()
                .and_then(LaneStart::parse)
                .ok_or_else(|| r#""start" must be "on-demand" or "eager""#.into())
        })
        .transpose()
}

pub(crate) fn listing(c: &Object) -> Result<bool, String> {
    c.get("listWhenDormant")
        .map_or(Some(true), Value::as_bool)
        .ok_or_else(|| "\"listWhenDormant\" must be true or false".into())
}

fn duration(c: &Object, key: &str, suffix: &str) -> Result<Option<f64>, String> {
    c.get(key)
        .map(|v| {
            number(v)
                .filter(|n| n.is_finite() && *n >= 0.)
                .ok_or_else(|| format!("\"{key}\" must be a number of 0 or more{suffix}"))
        })
        .transpose()
}

pub fn lane_of(value: &Value) -> Result<(RemoteLane, Option<&'static str>), String> {
    let c = value
        .as_object()
        .ok_or_else(|| format!("must be an object, got {}", squeal_json::to_string(value)))?;
    parse_lane(c, false)
}

pub(crate) fn parse_lane(
    c: &Object,
    pool: bool,
) -> Result<(RemoteLane, Option<&'static str>), String> {
    if pool {
        let mut keys = ENTRY_KEYS.to_vec();
        keys.push("maxLeases");
        known(c, &keys)?;
    } else {
        known(c, ENTRY_KEYS)?;
    }
    let (p, config) = machine(c)?;
    if c.get("runner").is_some() && c.get("runners").is_some() {
        return Err(r#"names both "runner" and "runners"; keep "runners""#.into());
    }
    let single = c.get("runner").map(|v| Value::Array(vec![v.clone()]));
    let runners = set(
        single.as_ref().or(c.get("runners")),
        "runners",
        REMOTE_RUNNERS,
        RemoteRunner::id,
    )?;
    let lanes = set(c.get("lanes"), "lanes", RemoteTier::ALL, RemoteTier::as_str)?;
    let edit = lanes.contains(&RemoteTier::Edit);
    let planning = c
        .get("planning")
        .map_or(
            Some(if edit {
                Planning::Remote
            } else {
                Planning::Local
            }),
            |v| v.as_str().and_then(Planning::parse),
        )
        .ok_or(r#""planning" must be "local" or "remote""#)?;
    let coverage = c
        .get("coverage")
        .map_or(
            Some(if edit {
                Coverage::Remote
            } else {
                Coverage::Off
            }),
            |v| v.as_str().and_then(Coverage::parse),
        )
        .ok_or(r#""coverage" must be "off" or "remote""#)?;
    let environment_mode = c
        .get("environmentMode")
        .map_or(Some(EnvironmentMode::RemoteKey), |v| {
            v.as_str().and_then(EnvironmentMode::parse)
        })
        .ok_or(r#""environmentMode" must be "match-local" or "remote-key""#)?;
    let start = start(c)?;
    let list_when_dormant = (!pool).then(|| listing(c)).transpose()?;
    let idle_sleep_minutes = duration(c, "idleSleepMinutes", "")?;
    let unused = duration(c, "deleteUnusedHours", " (0: never delete)")?;
    let hours = duration(c, "keepHours", " (0: never delete by age)")?;
    let keep = c
        .get("keep")
        .map_or(Some(1), whole)
        .ok_or("\"keep\" must be a whole number of 0 or more")?;
    let disk_check = disk_check(c, p)?;
    let when_lost = c
        .get("whenLost")
        .map_or(Some(WhenLost::Local), |v| {
            v.as_str().and_then(WhenLost::parse)
        })
        .ok_or(r#""whenLost" must be "local" or "not-run""#)?;
    let note = hours
        .zip(unused)
        .map(|_| r#"names both "keepHours" and "deleteUnusedHours"; "keepHours" is used"#);
    let text = |key| config.get(key).and_then(Value::as_str).map(str::to_owned);
    Ok((
        RemoteLane {
            provider: p.kind.into(),
            node: text("node").expect("validated"),
            cache: text("cache").expect("validated"),
            target: text("target"),
            provider_config: config,
            runners,
            lanes,
            planning,
            coverage,
            environment_mode,
            list_when_dormant,
            start,
            idle_sleep_minutes,
            keep,
            keep_hours: hours.or(unused).unwrap_or(8.),
            disk_check,
            when_lost,
        },
        note,
    ))
}

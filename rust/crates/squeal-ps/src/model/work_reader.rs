//! `work.ts`'s per-daemon read (`readOne`): the queries, the meta slots and their formats.

use super::*;

pub(in crate::model) const PENDING: &str = "SELECT pending, count(*) AS n FROM test_file_keys
  WHERE worktree_id = ? AND pending IS NOT NULL GROUP BY pending";
pub(super) const OPEN_RUNS: &str =
    "SELECT worktree_id, id, test_files, checkpoint_id, started_at FROM runs
  WHERE end_state IS NULL ORDER BY started_at, rowid";
pub(super) const OPEN_CHECKPOINTS: &str = "SELECT id, test_files, started_at FROM checkpoints
  WHERE worktree_id = ? AND completed_at IS NULL AND started_at >= ? ORDER BY started_at, rowid";
pub(super) const CONSUMERS: &str = "SELECT session_id, agent_id FROM consumers
  WHERE worktree_id = ? ORDER BY session_id, agent_id";

/// What the `slowTier` row tells: whether slow work waits, and the files of the slow run.
pub(super) struct Slow {
    pub(super) waits: bool,
    pub(super) running: Vec<JsString>,
}

/// `slowOf(toSlowActivity(v))`: `None` (unknown) for a format this release does not know.
pub(super) fn slow_of(value: Option<&Value>) -> Option<Slow> {
    let none = || Slow {
        waits: false,
        running: Vec::new(),
    };
    let value = value?;
    if value.is_null() {
        return Some(none());
    }
    if !matches!(value, Value::Object(_) | Value::Array(_)) {
        return None;
    }
    let v = value.as_object();
    let field = |k: &str| v.and_then(|o| o.get(k));
    let kind = field("kind").and_then(Value::as_str);
    let waits_for = field("for").and_then(Value::as_str);
    if kind == Some("waiting")
        && waits_for.is_some_and(|w| ["fast", "idle", "slot", "pool", "load"].contains(&w))
    {
        return Some(Slow {
            waits: true,
            running: Vec::new(),
        });
    }
    if kind == Some("running")
        && let Some(path) = field("path").and_then(text_of)
        && field("since").and_then(number_of).is_some()
    {
        let paths: Vec<&Value> = field("paths")
            .and_then(Value::as_array)
            .map(|a| a.iter().collect())
            .unwrap_or_default();
        let several = paths.len() > 1 && paths.iter().all(|p| p.as_js_str().is_some());
        let running = if several {
            paths.iter().filter_map(|p| text_of(p)).collect()
        } else {
            vec![path]
        };
        return Some(Slow {
            waits: true,
            running,
        });
    }
    None
}

/// `toCheckpointLanes`: a checkpoint's lane by id, `fast` or `slow`; `None` for no object.
pub(super) fn checkpoint_lanes(value: Option<&Value>) -> Option<Vec<(JsString, String)>> {
    let entries: Vec<(JsString, &Value)> = match value? {
        Value::Object(o) => o.iter().map(|(k, v)| (k.clone(), v)).collect(),
        Value::Array(a) => a
            .iter()
            .enumerate()
            .map(|(i, v)| (JsString::from(i.to_string()), v))
            .collect(),
        _ => return None,
    };
    Some(
        entries
            .into_iter()
            .filter_map(|(id, lane)| match lane.as_str() {
                Some(l @ ("fast" | "slow")) => Some((id, l.to_owned())),
                _ => None,
            })
            .collect(),
    )
}

/// `readDaemonUsed(value, startedAt)`.
pub(super) fn read_daemon_used(value: Option<&str>, started_at: f64) -> Option<LastUse> {
    let parsed = squeal_json::parse(value?).ok()?;
    let o = parsed.as_object()?;
    if o.get("v").and_then(number_of) != Some(1.0) {
        return None;
    }
    let epoch = |k: &str| {
        o.get(k)
            .and_then(number_of)
            .filter(|n| n.trunc() == *n && n.abs() <= 9_007_199_254_740_991.0 && *n >= 0.0)
    };
    let (used_at, active_at) = (epoch("usedAt")?, epoch("activeAt")?);
    (used_at >= started_at).then_some(LastUse { used_at, active_at })
}

pub(super) struct Reader<'a> {
    pub(super) db: &'a Connection,
    pub(super) d: &'a FoundDaemon,
    pub(super) table: &'a ProcessTable,
    pub(super) namespace: Option<&'a str>,
    pub(super) own_start: &'a dyn Fn(&FoundDaemon, f64) -> Option<bool>,
}

impl Reader<'_> {
    pub(super) fn meta_text(&self, key: &str) -> Result<Option<String>, String> {
        let row = get(self.db, "SELECT value FROM meta WHERE key = ?", [key])?;
        Ok(match row.as_ref().and_then(|r| r.get("value")) {
            Some(rusqlite::types::Value::Text(t)) => Some(t.clone()),
            _ => None,
        })
    }

    /// `meta(row, what, decode, absent)`: `Ok(Some(absent))` without a row, `Ok(None)` (and
    /// named) in a format it does not know.
    pub(super) fn meta<T>(
        &self,
        prefix: &str,
        what: &str,
        decode: impl Fn(Option<&Value>) -> Option<T>,
        absent: T,
        named: &mut Vec<PsUnknown>,
    ) -> Result<Option<T>, String> {
        let id = self.d.worktree_id.as_deref().unwrap_or("");
        let key = format!("{prefix}{id}");
        let Some(text) = self.meta_text(&key)? else {
            return Ok(Some(absent));
        };
        let parsed = squeal_json::parse(&text).ok();
        if let Some(value) = decode(parsed.as_ref()) {
            return Ok(Some(value));
        }
        self.name(named, what, format!("its {key} {UNKNOWN}"));
        Ok(None)
    }

    pub(super) fn name(&self, named: &mut Vec<PsUnknown>, what: &str, why: String) {
        let pid = squeal_json::number(self.d.row.pid);
        named.push(PsUnknown::new(format!("daemon {pid} {what}"), why));
    }

    pub(super) fn test_files(row: &Row) -> Result<Vec<Value>, String> {
        match json_parse(&row.text("test_files")?)? {
            Value::Array(files) => Ok(files),
            _ => Err("test_files is not a list".to_owned()),
        }
    }

    pub(super) fn read(
        &self,
        runs: &mut Option<Vec<Row>>,
        named: &mut Vec<PsUnknown>,
    ) -> Result<DaemonWork, String> {
        let d = self.d;
        let id = d.worktree_id.clone().unwrap_or_default();
        let row = get(self.db, "SELECT * FROM worktrees WHERE id = ?", [&id])?;
        let started_at = match &row {
            None => None,
            Some(r) => r.num_or_null("daemon_started_at")?,
        };
        let version = match &row {
            None => None,
            Some(r) => r.text_or_null("daemon_version")?,
        };
        let theirs = started_at.is_some_and(|s| (self.own_start)(d, s) == Some(false));
        if theirs {
            self.name(
                named,
                "work",
                format!("its row is a predecessor's: its record, token and last use are {UNKNOWN} until it registers"),
            );
        }
        let token = match started_at {
            Some(s) if !theirs => self
                .meta(
                    "daemon-token:",
                    "token",
                    |v| {
                        let o = v?.as_object()?;
                        let token = o.get("token")?.as_js_str()?.clone();
                        let same = o.get("startedAt").and_then(number_of) == Some(s)
                            && match &version {
                                None => o.get("squealVersion").is_some_and(Value::is_null),
                                Some(v) => o
                                    .get("squealVersion")
                                    .and_then(Value::as_js_str)
                                    .is_some_and(|given| *given == **v),
                            };
                        Some(same.then_some(token))
                    },
                    None,
                    named,
                )?
                .flatten(),
            _ => None,
        };
        let record = match &row {
            Some(r) if !theirs => record_of(r, token.clone())?,
            _ => None,
        };
        let (mut pending, mut running) = (0.0, 0.0);
        for r in all(self.db, PENDING, [&id])? {
            let state = r.text("pending")?;
            let n = r.num("n")?;
            match state.as_str() {
                "queued" => pending = n,
                "running" => running = n,
                _ => {}
            }
        }
        let slow = self.meta(
            "slow-tier:",
            "slowWaiting",
            slow_of,
            Slow {
                waits: false,
                running: vec![],
            },
            named,
        )?;
        let mut lanes: Option<Option<Vec<(JsString, String)>>> = None;
        let mut lane_of =
            |checkpoint: &str, named: &mut Vec<PsUnknown>| -> Result<Option<String>, String> {
                if lanes.is_none() {
                    lanes = Some(self.meta(
                        "checkpoint-lanes.",
                        "checkpoint lanes",
                        checkpoint_lanes,
                        vec![],
                        named,
                    )?);
                }
                Ok(lanes
                    .as_ref()
                    .and_then(|l| l.as_ref())
                    .and_then(|l| l.iter().find(|(k, _)| *k == checkpoint))
                    .map(|(_, lane)| lane.clone()))
            };
        let since = if theirs {
            f64::INFINITY
        } else {
            started_at.unwrap_or(f64::INFINITY)
        };
        if runs.is_none() {
            let open = all(self.db, OPEN_RUNS, [])?;
            // `openRuns` keys them by `str(r, "worktree_id")`, which throws on another type.
            for r in &open {
                r.text("worktree_id")?;
            }
            *runs = Some(open);
        }
        let own_runs: Vec<&Row> = runs
            .as_ref()
            .into_iter()
            .flatten()
            .filter(|r| matches!(r.get("worktree_id"), Some(rusqlite::types::Value::Text(t)) if *t == id))
            .collect();
        let mut kept = Vec::new();
        for r in own_runs {
            if r.num("started_at")? >= since {
                kept.push(r);
            }
        }
        let mut tiers = Vec::new();
        for r in kept {
            let checkpoint_id = r.text_or_null("checkpoint_id")?;
            let files = Self::test_files(r)?;
            let slow_run = files.iter().any(|f| {
                let path = f
                    .as_object()
                    .and_then(|o| o.get("path"))
                    .and_then(Value::as_js_str);
                path.is_some_and(|p| {
                    slow.as_ref()
                        .is_some_and(|s| s.running.iter().any(|run| run == p))
                })
            });
            let lane = slow
                .as_ref()
                .map(|_| if slow_run { "slow" } else { "fast" });
            let run_id = r.text("id")?;
            let by_checkpoint = match &checkpoint_id {
                None => None,
                Some(c) => lane_of(c, named)?,
            };
            tiers.push(PsTier {
                run_id,
                lane: by_checkpoint.or(lane.map(str::to_owned)),
                files: files.len() as f64,
                started_at: r.num("started_at")?,
                checkpoint_id,
            });
        }
        let mut checkpoints = Vec::new();
        for r in all(self.db, OPEN_CHECKPOINTS, rusqlite::params![&id, since])? {
            let cid = r.text("id")?;
            let started = r.num("started_at")?;
            let lane = lane_of(&cid, named)?;
            checkpoints.push(PsCheckpoint {
                id: cid,
                started_at: started,
                lane,
                files: Self::test_files(&r)?.len() as f64,
            });
        }
        let slots = |v: Option<&Value>| v.and_then(Value::as_object).cloned();
        let harnesses = self.meta(
            "harness-process:",
            "consumer harnesses",
            slots,
            Default::default(),
            named,
        )?;
        let versions = self.meta(
            "consumer-version:",
            "consumer versions",
            slots,
            Default::default(),
            named,
        )?;
        let alive = alive_in(self.table, self.namespace);
        let mut consumers = Vec::new();
        for r in all(self.db, CONSUMERS, [&id])? {
            let session_id = r.text("session_id")?;
            let agent_id = r.text("agent_id")?;
            let of = format!("{session_id}\n{agent_id}");
            let harness = match harnesses.as_ref().and_then(|s| s.get(&of)) {
                None => None,
                Some(v) => {
                    let h = to_harness(v);
                    if h.is_none() {
                        self.name(
                            named,
                            &format!("consumer {session_id} harness"),
                            format!("its slot {UNKNOWN}"),
                        );
                    }
                    h
                }
            };
            let version = match versions.as_ref().and_then(|s| s.get(&of)) {
                None => None,
                Some(v) => {
                    let t = text_of(v);
                    if t.is_none() {
                        self.name(
                            named,
                            &format!("consumer {session_id} version"),
                            format!("its slot {UNKNOWN}"),
                        );
                    }
                    t
                }
            };
            consumers.push(ConsumerState {
                alive: alive(harness.as_ref()),
                session_id,
                agent_id,
                harness,
                version,
            });
        }
        let used_key = format!("daemon-used:{id}");
        let used_text = self.meta_text(&used_key)?;
        let last_use = match started_at {
            Some(s) if !theirs => read_daemon_used(used_text.as_deref(), s),
            _ => None,
        };
        if last_use.is_none() && record.is_some() {
            let why = match used_text {
                Some(_) => format!("its {used_key} is a predecessor's or {UNKNOWN} (D9)"),
                None => "its daemon records no last use: a release before D9 (D9)".to_owned(),
            };
            self.name(named, "lastUsedAt", why);
        }
        let root = match (&d.root, &row) {
            (Some(root), _) => Some(root.clone()),
            (None, Some(r)) => r.text_or_null("root")?,
            (None, None) => None,
        };
        if root.is_none() {
            self.name(
                named,
                "settings",
                "its root is unknown: the defaults stand in".to_owned(),
            );
        }
        let finite = |v: Option<&Value>| v.and_then(number_of).filter(|n| n.is_finite()).map(Some);
        let departed_at = self
            .meta("departed:", "departedAt", finite, None, named)?
            .flatten();
        Ok(DaemonWork {
            record,
            recorded_started_at: started_at,
            token,
            pending,
            running,
            tiers,
            checkpoints,
            consumers,
            departed_at,
            slow_waiting: slow.map(|s| s.waits),
            last_use,
            settings: settings_of(root.as_deref()),
        })
    }
}

/// `recordOf`: the row's daemon record; `None` when it names no socket.
pub(super) fn record_of(
    row: &Row,
    token: Option<JsString>,
) -> Result<Option<DaemonRecord>, String> {
    let Some(socket_path) = row.text_or_null("daemon_socket")? else {
        return Ok(None);
    };
    Ok(Some(DaemonRecord {
        socket_path,
        started_at: row.num("daemon_started_at")?,
        heartbeat_at: row.num("daemon_heartbeat_at")?,
        heartbeat_interval_ms: row.num("daemon_heartbeat_interval_ms")?,
        squeal_version: row.text("daemon_version")?,
        token,
    }))
}

use super::{Header, InvalidTime, J, Value};
use squeal_json::object;
use squeal_text::{daemon::*, js, words::list_paths, zone::utc_time_text};

pub(super) fn death(d: &Death) -> J {
    if d.runs.is_empty() {
        return "died without shutting down, between runs".into();
    }
    let files: Vec<_> = d
        .runs
        .iter()
        .flat_map(|run| &run.test_files)
        .map(test_file_label)
        .collect();
    js![
        "died without shutting down while running ",
        list_paths(&files, DIED_FILES_SHOWN as f64)
    ]
}

pub(super) fn since(d: &Down) -> String {
    d.since.map_or_else(
        || "no daemon is running".into(),
        |at| format!("no daemon has validated since {}", utc_time_text(at)),
    )
}

fn died(d: &Down) -> J {
    d.died.as_ref().map_or_else(J::new, |x| {
        js![" The last daemon ", death(x), ". ", DEATH_CAUSE]
    })
}

fn start_text(d: &Down) -> String {
    let at = d
        .starting_since
        .map_or_else(String::new, |t| format!(" since {}", utc_time_text(t)));
    let stopped = if d.start_stopped {
        ", and it may be stopped: no results come until it runs again"
    } else {
        ""
    };
    format!("A daemon has been starting{at}{stopped}")
}

pub(super) fn capitalize(s: &J) -> J {
    let Some(Ok(first)) = s.code_points().next() else {
        return s.clone();
    };
    js![
        first.to_uppercase().to_string(),
        s.slice(first.len_utf16(), s.len_utf16())
    ]
}

pub fn gone(d: &Down) -> bool {
    !d.stopped
        && !d.resting
        && d.stopping.is_none()
        && d.starting_since.is_none()
        && d.heartbeat_late.is_none()
}

impl Header {
    fn live_sentence(&self, c: &J) -> Result<J, InvalidTime> {
        let Some(live) = &self.daemon else {
            return Ok(J::new());
        };
        let as_of = format!("; results are as of revision {}.", self.revision());
        if let Some(s) = live.stopping() {
            return Ok(js![" The daemon is ", stopping_text(s, c, None)?, as_of]);
        }
        Ok(match live {
            Daemon::Alive(a) => match &a.short {
                Some(short) => js![" The daemon is up: ", short_text(short, c)?, "."],
                None => J::new(),
            },
            Daemon::Down(d) if d.starting_since.is_some() => {
                let text = if d.start_slow || d.start_stopped {
                    start_text(d)
                } else {
                    "A daemon is starting".into()
                };
                js![" ", text, as_of, died(d)]
            }
            Daemon::Down(d) if d.stopped && d.until_start => js![
                " The daemon is ",
                until_start_text(c),
                "; no edit or Git operation starts one",
                as_of
            ],
            Daemon::Down(d) if d.stopped => js![
                " The daemon is stopped by request (`",
                c,
                " stop`); a hook starts one at the next edit, or run `",
                c,
                " start`",
                as_of,
                " ",
                hold_across_edits_text(c)
            ],
            Daemon::Down(d) if d.resting => js![" The daemon stopped while unused", as_of],
            Daemon::Down(d) => {
                if let Some(age) = d.heartbeat_late {
                    js![
                        " The daemon's heartbeat is late: ",
                        late_heartbeat_detail(age, d.since)?,
                        as_of
                    ]
                } else {
                    let restart = if d.died.is_some() {
                        js![" `", c, " start` starts one."]
                    } else {
                        J::new()
                    };
                    js![" ", capitalize(&since(d).into()), as_of, died(d), restart]
                }
            }
        })
    }

    fn installs(&self) -> J {
        if self.awaiting && !matches!(self.daemon, Some(Daemon::Down(_))) {
            let place = if self.missing.is_empty() {
                "in this worktree".into()
            } else {
                js![
                    "at this worktree's root or in ",
                    list_paths(&self.missing, 3.)
                ]
            };
            let install = self.install.as_ref().map_or_else(
                || J::from("Install them"),
                |c| js!["Run `", c, "` to install them"],
            );
            return js![
                " No dependencies are installed ",
                place,
                ", so Squeal runs none of its tests and inherits none of their results. ",
                install,
                ": Squeal then inherits the results other worktrees recorded for the same code and dependencies, and runs the rest."
            ];
        }
        if self.installed == Some(false) {
            return " No dependencies are installed in this worktree; failures that cannot find a package are expected until an install.".into();
        }
        self.lockfile.as_ref().map_or_else(J::new, |p| {
            js![
                " These results follow a dependency install (",
                p,
                " changed)."
            ]
        })
    }

    /// Whether the text of a start says why a runner has no listing. As
    /// `daemon_text` and `with_failed`.
    pub fn names_failed(&self) -> bool {
        let silent = |d: &Down| d.start_slow || d.start_stopped || gone(d);
        !self.settings_held()
            && (self.listed || !matches!(&self.daemon, Some(Daemon::Down(d)) if silent(d)))
    }

    pub(super) fn daemon_text(&self, c: &J, recorded_failures: bool) -> Result<J, InvalidTime> {
        if !self.listed {
            if let Some(Daemon::Down(d)) = &self.daemon {
                let none = if recorded_failures {
                    "test files are not listed yet"
                } else {
                    "Squeal has no results in this worktree yet"
                };
                if d.start_slow || d.start_stopped {
                    return Ok(js![start_text(d), ", and ", none, ".", died(d)]);
                }
                if gone(d) {
                    return Ok(js![
                        capitalize(&none.into()),
                        ", and no daemon is running; `",
                        c,
                        " start` starts one.",
                        died(d)
                    ]);
                }
            }
            let why = if self.settings_held() {
                "Squeal has no results in this worktree yet.".into()
            } else if let Some(failed) = &self.failed {
                js![
                    "Test files are not listed: ",
                    failed,
                    ". Squeal tries again at once after an edit."
                ]
            } else if self.dormant {
                js![
                    "Tests not listed: remote dormant (starts on first code edit or squeal run). `",
                    c,
                    " status --wait 60000 <path>...` on a code path wakes it and waits for its files."
                ]
            } else if recorded_failures {
                js![
                    "Test files are not listed yet. `",
                    c,
                    " status --wait 60000 <path>...` waits for the files you change."
                ]
            } else {
                squeal_text::work::header::no_results_text(c)
            };
            let live = match &self.daemon {
                Some(Daemon::Down(d)) if d.starting_since.is_some() => died(d),
                _ => self.live_sentence(c)?,
            };
            return Ok(js![why, live, self.installs()]);
        }
        Ok(js![self.live_sentence(c)?, self.installs()])
    }

    pub fn restarts(&self) -> bool {
        matches!(&self.daemon, Some(Daemon::Down(d)) if gone(d) && d.died.is_some())
    }

    /// Canonical liveness slot. A short late heartbeat at registration counts as validating.
    pub fn told(&self, registration: bool) -> Value {
        let mut notes = Vec::new();
        let state = match &self.daemon {
            None => return Value::Null,
            Some(Daemon::Alive(_)) => {
                if let Some(id) = &self.short_id {
                    return object! {"state"=>"validating","notes"=>vec!["handoff ended short"],"short"=>id};
                } else {
                    "validating"
                }
            }
            Some(Daemon::Down(d)) => {
                if registration && d.heartbeat_late.is_some_and(|age| age < 60_000.) {
                    "validating"
                } else if d.stopping.is_some() {
                    "stopping"
                } else if d.starting_since.is_some() {
                    if d.died.is_some() {
                        notes.push("last one died")
                    }
                    if d.start_stopped {
                        notes.push("start stopped")
                    } else if d.start_slow {
                        notes.push("start slow")
                    }
                    "starting"
                } else if d.stopped {
                    "stopped by request"
                } else if d.resting {
                    "resting"
                } else if d.heartbeat_late.is_some() {
                    "heartbeat late"
                } else {
                    if d.died.is_some() {
                        notes.push("last one died")
                    }
                    "gone"
                }
            }
        };
        object! {"state"=>state,"notes"=>notes}
    }
}

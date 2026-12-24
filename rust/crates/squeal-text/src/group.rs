//! `src/core/state/group-text.ts`: a line per configured test group that is not all current.

use squeal_json::JsString;

use crate::js;
use crate::js::{js_min, num};
use crate::slow::{
    LaneWords, capitalized, current_text, pending_text, shared_wait_text, slot_wait_text,
};
use crate::views::{Activity, GroupTier, LaneWait, Moment, SlotWait, TierHeader};
use crate::words::{duration_text, plural};
use crate::zone::Zone;

/// `groupTierLines(header, command, only)`: the line of each group not all current, in
/// `checks` order; with `only`, of the groups it names.
pub fn group_tier_lines(
    header: &TierHeader,
    command: &JsString,
    only: Option<&[JsString]>,
    zone: &dyn Zone,
) -> Vec<JsString> {
    let late = header.late();
    header
        .group_tiers
        .iter()
        .flatten()
        .filter(|group| only.is_none_or(|only| only.contains(&group.name)))
        .filter_map(|group| group_tier_text(group, header.revision, late, command, zone))
        .collect()
}

/// `groupTierText(group, revision, late, command)`: one group's line; `None` while every listed
/// file of it is current, or none is listed.
pub fn group_tier_text(
    group: &GroupTier,
    revision: f64,
    late: bool,
    command: &JsString,
    zone: &dyn Zone,
) -> Option<JsString> {
    let lane = &group.lane;
    let open = lane.test_files - lane.current;
    if open <= 0.0 {
        return None;
    }
    let mut parts: Vec<JsString> = Vec::new();
    if lane.current > 0.0 {
        parts.push(format!("{} {}", num(lane.current), current_text(lane)).into());
    }
    if lane.pending > 0.0 {
        parts.push(group_pending_text(group, late, command, zone));
    }
    if lane.not_run > 0.0 {
        parts.push(
            format!(
                "{} not run at revision {}",
                num(lane.not_run),
                num(revision)
            )
            .into(),
        );
    }
    Some(js![
        group.name,
        ": ",
        plural(lane.test_files, "test file"),
        "; ",
        js::join(&parts, "; "),
        ". ",
        capitalized(&group_does(group)),
        "; ",
        group_run_text(group, command, open),
        "."
    ])
}

/// `groupPendingText`: a `commit` or `manual` group's queued files wait for a commit or a run.
fn group_pending_text(
    group: &GroupTier,
    late: bool,
    command: &JsString,
    zone: &dyn Zone,
) -> JsString {
    let lane = &group.lane;
    let held = matches!(group.at, Moment::Commit | Moment::Manual);
    if lane.activity.is_some() || !held {
        let words = LaneWords::Group(GroupWords(group));
        return pending_text(lane.pending, lane.activity.as_ref(), late, &words, zone);
    }
    let asked = requested_of(group);
    let waiting = lane.pending - asked;
    let mut parts: Vec<JsString> = Vec::new();
    if asked > 0.0 {
        let requests = requests_text(group, command);
        parts.push(js![num(asked), " queued by a request (", requests, ")"]);
    }
    if waiting > 0.0 {
        let what = if group.at == Moment::Commit {
            "a commit".into()
        } else {
            js!["`", command, " run ", group.name, "`"]
        };
        let outside = outside_text(group, waiting);
        parts.push(js![
            num(waiting),
            " pending",
            outside,
            ", waiting for ",
            what
        ]);
    }
    js::join(&parts, ", ")
}

/// `outsideText`: ` (a.e2e.ts)`, the pending files no request queued, when the state names them
/// all; else nothing.
fn outside_text(group: &GroupTier, waiting: f64) -> JsString {
    let paths = group.pending_outside.as_deref().unwrap_or(&[]);
    if paths.len() as f64 == waiting {
        js![" (", js::join(paths, ", "), ")"]
    } else {
        JsString::new()
    }
}

/// `requestedOf(group)`: of the group's pending files, those a request queued.
pub fn requested_of(group: &GroupTier) -> f64 {
    js_min(group.lane.pending, group.requested.unwrap_or(0.0))
}

/// `requestsText`: the requests that queue a held group's files.
fn requests_text(group: &GroupTier, command: &JsString) -> JsString {
    js![
        "`",
        command,
        " status --at <commit> --run` or `",
        command,
        " run ",
        group.name,
        " <path>...`"
    ]
}

/// `groupWords(group)`: a group's waits in its own words.
pub struct GroupWords<'a>(pub &'a GroupTier);

impl GroupWords<'_> {
    pub(crate) fn name(&self) -> &JsString {
        &self.0.name
    }

    pub(crate) fn waiting_for(&self, wait: LaneWait, why: Option<SlotWait>) -> JsString {
        let name = &self.0.name;
        match (wait, why) {
            (LaneWait::Fast, _) => followed_groups_text(&self.0.after),
            (LaneWait::Slot, Some(why)) => slot_wait_text(&js!["the ", name, " group's slot"], why),
            (LaneWait::Slot, None) => js![
                "capacity (whether the ",
                name,
                " group's slot or the shared worker pool holds it is not known)"
            ],
            (wait, _) => shared_wait_text(wait).into(),
        }
    }
}

/// `followedGroupsText(after)`: `an earlier group` without an `after`, else the groups'.
pub fn followed_groups_text(after: &[JsString]) -> JsString {
    if after.is_empty() {
        "an earlier group".into()
    } else {
        after_text(after)
    }
}

/// `afterText(names)`: `the unit group's files`, `the tests and unit groups' files`.
fn after_text(names: &[JsString]) -> JsString {
    match names.split_last() {
        Some((only, [])) => js!["the ", only, " group's files"],
        Some((last, rest)) => js![
            "the ",
            js::join(rest, ", "),
            " and ",
            last,
            " groups' files"
        ],
        // `names.at(-1)` of none: no caller passes an empty list.
        None => "the  and undefined groups' files".into(),
    }
}

/// `groupDoes(group)`: when Squeal runs the group's files, and whether Stop waits.
fn group_does(group: &GroupTier) -> JsString {
    let lane = &group.lane;
    let when = group_when_text(group);
    let asked = requested_of(group);
    let runs = if asked > 0.0 {
        requested_does(group, asked, &when)
    } else if lane.not_run == 0.0 {
        js!["Squeal runs them ", when]
    } else if lane.pending == 0.0 {
        js!["Squeal ", lane.not_queued(), " them"]
    } else {
        js![
            "Squeal runs the pending ones ",
            when,
            " and ",
            lane.not_queued(),
            " the rest"
        ]
    };
    let stop = lane.stop_wait_ms.map_or(String::new(), |ms| {
        format!(", and Stop waits up to {} for them", duration_text(ms))
    });
    js![runs, stop]
}

/// `requestedDoes`: what Squeal does with a held group's requested files, and with the rest.
fn requested_does(group: &GroupTier, asked: f64, when: &JsString) -> JsString {
    let lane = &group.lane;
    let now = if asked == lane.pending {
        "runs them now"
    } else {
        "runs the requested ones now"
    };
    let rest = lane.pending - asked;
    if rest == 0.0 && lane.not_run == 0.0 {
        return js!["Squeal ", now];
    }
    if rest == 0.0 {
        return js!["Squeal ", now, " and ", lane.not_queued(), " the rest"];
    }
    let queued = js!["the other pending ones ", when];
    if lane.not_run == 0.0 {
        js!["Squeal ", now, ", ", queued]
    } else {
        js![
            "Squeal ",
            now,
            ", ",
            queued,
            ", and ",
            lane.not_queued(),
            " the rest"
        ]
    }
}

/// `groupWhenText(group)`: when Squeal runs the group's queued files, by its moment and `after`.
pub fn group_when_text(group: &GroupTier) -> JsString {
    let following = if group.after.is_empty() {
        JsString::new()
    } else {
        js![" and after ", after_text(&group.after)]
    };
    match group.at {
        Moment::Edit => {
            let quiet = if group.quiet_ms > 0.0 {
                format!(" once no edit came for {}", duration_text(group.quiet_ms))
            } else {
                String::new()
            };
            js!["after each edit", quiet, following]
        }
        Moment::Pause | Moment::Stop => js!["when the agent pauses", following],
        Moment::Commit => "at each commit".into(),
        Moment::Manual => "only on request".into(),
    }
}

/// `groupRunText(group, command, open)`: `squeal run <group> --wait 60000` and what it does.
pub fn group_run_text(group: &GroupTier, command: &JsString, open: f64) -> JsString {
    let lane = &group.lane;
    let one = open == 1.0;
    let results = if one { "its result" } else { "their results" };
    let requested = lane.not_run == 0.0 && requested_of(group) == lane.pending;
    let activity_waits = matches!(lane.activity, Some(Activity::Waiting { .. }));
    let waiting = !requested && (group.at != Moment::Edit || lane.not_run > 0.0 || activity_waits);
    let does = if waiting {
        format!(
            "runs {} now and waits for {results}",
            if one { "it" } else { "them" }
        )
    } else {
        format!("waits for {results}")
    };
    js!["`", command, " run ", group.name, " --wait 60000` ", does]
}

//! The lane status names for a file (`laneFor`, `src/core/scheduler/slow.ts`; `groupLane`,
//! `isGroupLane`, `src/core/types/scheduler.ts`), from its group and its project's runner.

use crate::input::PolicyView;
use crate::lanes::{SLOW_GROUP, TESTS_GROUP};
use crate::model::TestFileRef;

/// `SLOW_LANE_PREFIX`.
pub const SLOW_LANE_PREFIX: &str = "slow:";
/// `GROUP_LANE_PREFIX`.
const GROUP_LANE_PREFIX: &str = "group:";

/// `groupLane(group, runnerLane)`.
pub fn group_lane(group: &str, runner_lane: &str) -> String {
    if group == TESTS_GROUP {
        return runner_lane.to_owned();
    }
    if group == SLOW_GROUP {
        return format!("{SLOW_LANE_PREFIX}{runner_lane}");
    }
    format!("{GROUP_LANE_PREFIX}{group}:{runner_lane}")
}

/// `laneFor(policy, ref, kindOfProject(policy, ref.project))`.
pub fn lane_for(policy: &dyn PolicyView, file: &TestFileRef) -> String {
    group_lane(policy.group_of(file), policy.runner_kind(&file.project))
}

/// `isGroupLane(lane)`: a lane of a group other than `tests`.
pub fn is_group_lane(lane: &str) -> bool {
    lane.starts_with(SLOW_LANE_PREFIX) || lane.starts_with(GROUP_LANE_PREFIX)
}

/// The moment of the group `name` (`groupView(policy).of(ref).at`).
pub fn group_at<'p>(policy: &'p dyn PolicyView, name: &str) -> &'p str {
    policy
        .groups()
        .iter()
        .find(|g| g.name == name)
        .map_or("edit", |g| g.at.as_str())
}

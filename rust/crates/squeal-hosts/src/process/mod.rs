pub mod command;
pub mod group;
pub mod pool;
pub mod split;

pub const DEFAULT_NICE: u8 = 10;

/// The settled `runner.nice` is an integer from 0 to 19. Keep it with the
/// worktree, not a process-global setting shared by unrelated hosts.
pub fn runner_nice(policy: &squeal_policy::LoadedPolicy) -> u8 {
    use squeal_json::Value;
    match policy.policy.get("runner").and_then(|r| r.get("nice")) {
        Some(Value::Int(n)) => *n as u8,
        Some(Value::Real(n)) => *n as u8,
        _ => DEFAULT_NICE,
    }
}

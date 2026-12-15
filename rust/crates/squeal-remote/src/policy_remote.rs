//! The project can prohibit user-selected remotes but cannot supply an SSH target.
//! Keep the validation, defaults and per-index diagnostics in squeal-policy's REMOTE_SHAPE.
use crate::{
    commands_there::{CommandNeeds, command_needs},
    dormant::runners_used,
    pool_router::RouterOptions,
    pools::{RemotePool, RemoteStack},
};
use squeal_json::{JsString, Value};
pub use squeal_policy::{InputMatcher, LoadedPolicy, load_policy};
use std::sync::Arc;

pub type PolicyReader = Arc<dyn Fn() -> LoadedPolicy + Send + Sync>;
#[derive(Debug)]
pub struct RemotePolicy {
    pub allowed: bool,
    pub commands: CommandNeeds,
    pub always_local: InputMatcher,
    pub needs_repository: InputMatcher,
    pub refuse_ignored: bool,
    pub setup: Option<JsString>,
}
impl From<&LoadedPolicy> for RemotePolicy {
    fn from(loaded: &LoadedPolicy) -> Self {
        let remote = loaded.policy.get("remote").expect("settled remote policy");
        let matcher = |name: &str| {
            InputMatcher::new(
                remote[name]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(Value::as_js_str),
            )
            .expect("validated globs")
        };
        Self {
            allowed: remote["allowed"] == Value::Bool(true),
            commands: command_needs(&loaded.policy.get("requires").unwrap()["commands"])
                .expect("validated commands"),
            always_local: matcher("alwaysLocal"),
            needs_repository: matcher("needsRepository"),
            refuse_ignored: remote["ignoredInputs"] == "refuse",
            setup: remote["setup"].as_js_str().cloned(),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Eligibility {
    All,
    Local,
    None,
}
impl RemotePolicy {
    pub fn pools_allowed(&self, stack: &RemoteStack) -> Eligibility {
        if self.allowed {
            Eligibility::All
        } else if stack.pools.iter().any(RemotePool::is_local) {
            Eligibility::Local
        } else {
            Eligibility::None
        }
    }
}
/// A walk must see a reload, not the policy that happened to create the router.
pub fn configure_router(router: &mut RouterOptions, policy: PolicyReader) {
    let p = policy.clone();
    let env = router.room.env.clone();
    router.allowed = Arc::new(move || RemotePolicy::from(&p()).allowed);
    router.used = Arc::new(move || runners_used(env.root(), &policy()));
}

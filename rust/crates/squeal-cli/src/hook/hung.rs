//! 032-902: a tool call or a session start beside a daemon that hangs says so,
//! once per consumer, and a later tool call that one answers again.
use super::provider::Client;
use squeal_daemon::{
    invocation::plan,
    waiter_lock::{self, Told},
};
use squeal_hooks::{Event, shell::Call};
use squeal_json::JsString;

/// The events that can print it. A session that was compacted goes on.
pub(super) fn speaks(event: &Event) -> bool {
    match event {
        Event::Start { source } => source.as_ref().is_none_or(|s| s != "compact"),
        Event::PostToolBatch { .. } | Event::PostToolUse | Event::PreInvocation { .. } => true,
        _ => false,
    }
}

/// `answered`: the call got its answer. Else `client.hung` says why not.
pub(super) fn news(client: &mut Client<'_>, call: &Call<'_>, answered: bool) -> Option<JsString> {
    let hung = client.hung.take();
    // Without an engine nothing validates here, whoever answers.
    if if answered {
        !client.engine
    } else {
        hung.is_none()
    } {
        return None;
    }
    let layout = client.roots.borrow_mut().lookup(call.at).ok()?;
    let key = plan::key(call).ok()?;
    if answered {
        let again = waiter_lock::answers_again(&layout, &key).ok()?;
        return again.then(|| "SQUEAL · a daemon is validating again: it answers calls.".into());
    }
    let hung = hung?;
    if !waiter_lock::tell_hung(&layout, &key, (hung.pid, hung.start)).ok()? {
        return None;
    }
    client.told = Some((layout, key, Told::Hung));
    let line =
        format!("SQUEAL · Not validated: {hung}; no change has a result until it validates again.");
    Some(line.into())
}

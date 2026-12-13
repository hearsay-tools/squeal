//! The shared operations behind one normalized shell event. No store or transport here.
use super::{Answer, Call, Event, Fault, Harness, JsString, Location};
use crate::WaitingStop;

pub type Text = Result<Option<JsString>, Fault>;

pub enum Stop {
    Silent,
    News(JsString),
    Block(JsString),
}

#[derive(Clone, Copy)]
pub struct Tool<'a> {
    pub name: &'a JsString,
    pub cwd: &'a JsString,
    pub command: Option<&'a JsString>,
}

/// Decision-side seam. A socket client sends one event, *not* one request per method.
/// Implement on the owner side; Consumer is a scoped handle, not a held transaction.
pub trait Decisions {
    type Consumer;
    type Command;
    fn start_session(&mut self, call: &Call) -> Text;
    fn submit_prompt(&mut self, call: &Call, register: bool) -> Text;
    fn stop_turn(
        &mut self,
        call: &Call,
        active: bool,
        quiet: bool,
        traits: WaitingStop,
    ) -> Result<Stop, Fault>;
    fn stop_slow(&mut self, call: &Call, traits: WaitingStop) -> Text;
    fn stop_fork(&mut self, call: &Call) -> Result<(), Fault>;
    fn wait_idle(&mut self, call: &Call, ms: u32) -> Text;
    fn open(&mut self, call: &Call) -> Result<Option<Self::Consumer>, Fault>;
    fn deliver(&mut self, consumer: Self::Consumer, edited: bool) -> Text;
    fn end_turn(&mut self, consumer: Self::Consumer) -> Result<(), Fault>;
    /// Resolve policy before recognition and before opening a consumer.
    fn before_tool(&mut self, call: &Call, tool: Tool) -> Result<(), Fault>;
    fn test_command_of(
        &mut self,
        at: &Location,
        tool: Tool,
    ) -> Result<Option<Self::Command>, Fault>;
    fn deny_on_regression(
        &mut self,
        consumer: &Self::Consumer,
        edit: bool,
        name: &JsString,
        command: &JsString,
    ) -> Text;
    fn now_ms(&self) -> i64;
    fn deny_current_test_command(
        &mut self,
        consumer: Self::Consumer,
        command: Self::Command,
        now: i64,
    ) -> Text;
}

impl Call<'_> {
    pub fn dispatch(&self, d: &mut impl Decisions) -> Result<Answer, Fault> {
        use Answer::*;
        use Event::*;
        let waiting = self
            .harness
            .traits()
            .waiting_stop
            .ok_or(Fault("not a shell"))?;
        let context = match self.event {
            Start { .. } | SubagentStart { .. } => d.start_session(self)?,
            Prompt { interactive } => d.submit_prompt(self, *interactive)?,
            PreInvocation { first: true } => d.submit_prompt(self, true)?,
            PostToolBatch { .. } | PostToolUse | PreInvocation { first: false } => {
                let Some(consumer) = d.open(self)? else {
                    return Ok(Silent);
                };
                d.deliver(
                    consumer,
                    !matches!(self.event, PostToolBatch { edited: false }),
                )?
            }
            Interrupt | Stop { guarded: true, .. } => {
                if let Some(consumer) = d.open(self)? {
                    d.end_turn(consumer)?;
                }
                return Ok(Silent);
            }
            SubagentStop { fork: true, .. } => {
                d.stop_fork(self)?;
                return Ok(Silent);
            }
            Stop { active, .. } | SubagentStop { active, .. } => {
                let child = matches!(self.event, SubagentStop { .. });
                let quiet = *active && !child && self.harness != Harness::ClaudeCode;
                return Ok(match d.stop_turn(self, *active, quiet, waiting)? {
                    self::Stop::Silent => Silent,
                    self::Stop::News(s) if self.harness == Harness::ClaudeCode => Context(s),
                    self::Stop::News(_) if child => Silent,
                    self::Stop::News(s) | self::Stop::Block(s) => self.hold(s),
                });
            }
            StopSlow { guarded: true } => return Ok(Silent),
            StopSlow { guarded: false } => {
                return Ok(d.stop_slow(self, waiting)?.map_or(Silent, |s| self.hold(s)));
            }
            Wait { timeout_ms } => return Ok(d.wait_idle(self, *timeout_ms)?.map_or(Silent, Wake)),
            Before { tool, command, cwd } => {
                let tool = Tool {
                    name: tool,
                    command: command.as_ref(),
                    cwd,
                };
                return Ok(self.before(d, tool)?.map_or(Silent, Deny));
            }
            _ => return Err(Fault("unexpected hook event")),
        };
        Ok(context.map_or(Silent, Context))
    }

    fn hold(&self, text: JsString) -> Answer {
        if self.harness == Harness::Antigravity {
            Answer::Continue(text)
        } else {
            Answer::Block(text)
        }
    }

    fn before(&self, d: &mut impl Decisions, tool: Tool) -> Text {
        let traits = self.harness.traits();
        d.before_tool(self, tool)?;
        let command = if tool.name == traits.shell_tool {
            d.test_command_of(
                self.at,
                Tool {
                    name: &"Bash".into(),
                    ..tool
                },
            )?
        } else {
            None
        };
        let edit = traits.edit_tools.iter().any(|name| tool.name == *name);
        if !traits.before_every_call && !edit && command.is_none() {
            return Ok(None);
        }
        let Some(consumer) = d.open(self)? else {
            return Ok(None);
        };
        let name = if tool.name.is_empty() {
            &JsString::from("tool")
        } else {
            tool.name
        };
        if (traits.before_every_call || edit)
            && let Some(reason) = d.deny_on_regression(&consumer, edit, name, self.command)?
        {
            return Ok(Some(reason));
        }
        match command {
            None => Ok(None),
            Some(cmd) => d.deny_current_test_command(consumer, cmd, d.now_ms()),
        }
    }
}

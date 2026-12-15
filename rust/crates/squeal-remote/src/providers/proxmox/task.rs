//! Only an OK task exit is success. A refusal of DELETE can mean the task
//! finished first; its status, not the stop request, settles this.
use super::{
    ProxmoxApi, ProxmoxError, ProxmoxTaskError,
    peer_text::{TASK, WITHHELD, classify},
    timing::bounded,
    tls::encode,
};
use crate::{provider::MachineResult, providers::bootstrap::pause};
use squeal_json::{Value, object};
use std::{
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

const PAGE: usize = 500;
const TAIL: usize = 20;
const TRUNCATED: &str = "[task log truncated before end]";
const UNAVAILABLE: &str = "[task log unavailable]";

fn path(node: &str, upid: &str) -> String {
    format!("/nodes/{}/tasks/{}", encode(node), encode(upid))
}

impl ProxmoxApi {
    fn task_name(&self, upid: &str) -> String {
        if self.proxied() {
            TASK.into()
        } else {
            self.redact(upid)
        }
    }
    fn until(&self, node: &str, upid: &str, cancel: Option<&AtomicBool>) -> MachineResult<Value> {
        let started = Instant::now();
        let (mut wait, max) = self.timing.task_poll_ms;
        let limit = self.timing.task_limit_ms;
        let url = format!("{}/status", path(node, upid));
        loop {
            let data = self.call("GET", &url, Value::Null, cancel)?;
            let Some(status) = data["status"].as_str() else {
                return Err(
                    format!("Proxmox task {} answered no status", self.task_name(upid)).into(),
                );
            };
            if status == "stopped" {
                return Ok(data);
            }
            if started.elapsed() > Duration::from_millis(limit) {
                let still = if self.proxied() {
                    "not stopped".into()
                } else {
                    format!("still {}", self.redact(status))
                };
                return Err(format!(
                    "Proxmox task {} {still} after {limit} ms",
                    self.task_name(upid)
                )
                .into());
            }
            pause(wait, cancel)?;
            wait = wait.saturating_mul(2).min(max);
        }
    }
    pub fn stop_task(&self, node: &str, upid: &str) -> MachineResult<Value> {
        if let Err(e) = self.call("DELETE", &path(node, upid), Value::Null, None)
            && !e.is::<ProxmoxError>()
        {
            return Err(e);
        }
        self.until(node, upid, None)
    }
    pub fn wait_task(
        &self,
        node: &str,
        upid: &str,
        cancel: Option<&AtomicBool>,
    ) -> MachineResult<()> {
        let data = self.until(node, upid, cancel)?;
        let exit = data["exitstatus"].as_str().unwrap_or("unknown");
        if exit == "OK" {
            return Ok(());
        }
        let tail = self.log_tail(&format!("{}/log", path(node, upid)));
        let (exitstatus, log_tail) = if self.proxied() {
            let words = classify(&format!("{exit}\n{}", tail.join("\n")));
            (
                if words.is_empty() {
                    "failed".into()
                } else {
                    words
                },
                vec![WITHHELD.into()],
            )
        } else {
            (
                self.redact(exit),
                tail.iter().map(|s| self.redact(s)).collect(),
            )
        };
        Err(ProxmoxTaskError {
            upid: self.task_name(upid),
            exitstatus,
            log_tail,
        }
        .into())
    }
    fn log_tail(&self, url: &str) -> Vec<String> {
        let deadline = Instant::now() + Duration::from_millis(self.timing.log_budget_ms);
        let mut tail = Vec::new();
        let result = bounded(deadline, None, |cut| {
            let mut start = 0;
            let mut jumped = false;
            while Instant::now() < deadline {
                let page = self.envelope(
                    "GET",
                    url,
                    object! {"start"=>start,"limit"=>PAGE as i64},
                    Some(cut),
                )?;
                let lines: Vec<String> = page["data"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|v| v.as_object().is_some())
                    .map(|v| match &v["t"] {
                        Value::Null => String::new(),
                        Value::String(s) => s.to_string_lossy().into_owned(),
                        t => squeal_json::to_string(t),
                    })
                    .collect();
                let count = lines.len();
                if jumped {
                    // A jump is not contiguous. Only the final slice can
                    // classify the failure, even when it is short.
                    if count == 0 {
                        tail.push(UNAVAILABLE.into());
                    } else {
                        tail = lines;
                    }
                    trim(&mut tail);
                    return Ok(());
                }
                tail.extend(lines);
                trim(&mut tail);
                if start == 0
                    && let Some(total) = page["total"].as_i64().filter(|n| *n >= 0)
                {
                    if total <= count as i64 {
                        return Ok(());
                    }
                    start = (total - TAIL as i64).max(0);
                    jumped = true;
                } else if count < PAGE {
                    return Ok(());
                } else {
                    start += count as i64;
                }
            }
            Err("log budget expired".into())
        });
        if result.is_err() {
            if Instant::now() < deadline {
                return vec![UNAVAILABLE.into()];
            }
            tail.push(TRUNCATED.into());
            trim(&mut tail);
        }
        tail
    }
}
fn trim(tail: &mut Vec<String>) {
    tail.drain(..tail.len().saturating_sub(TAIL));
}

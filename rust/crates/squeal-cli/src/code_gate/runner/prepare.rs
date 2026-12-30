//! A gate only runs the merge base's prepare declaration, once per selected node:test entry.
use super::{Instant, Runner, Value, list, object};
impl Runner {
    pub fn prepare(
        &mut self,
        project: &str,
        policy: Option<&squeal_json::Object>,
        reports: &mut Vec<Value>,
    ) -> bool {
        if let Some(ok) = self.prepared {
            return ok;
        }
        let ok = self.prepare_once(project, policy, reports);
        self.prepared = Some(ok);
        ok
    }
    fn prepare_once(
        &mut self,
        project: &str,
        policy: Option<&squeal_json::Object>,
        reports: &mut Vec<Value>,
    ) -> bool {
        if self.name != "node-test" || self.container {
            return true;
        }
        let entry = |p: &Value| p["name"] == project;
        let Some(current) = list(&self.policy["nodeTest"]).iter().find(|p| entry(p)) else {
            return false;
        };
        let base = policy
            .and_then(|p| p.get("nodeTest"))
            .unwrap_or(&self.policy["nodeTest"]);
        let declared = list(base)
            .iter()
            .find(|p| entry(p))
            .and_then(|p| p.get("prepare"));
        let Some(prepare) = declared.or_else(|| current.get("prepare")) else {
            return true;
        };
        let args = super::super::strings(&prepare["command"]);
        if args.is_empty() {
            return false;
        }
        let start = Instant::now();
        let until = prepare["timeoutSeconds"]
            .as_i64()
            .map_or(self.end, |s| self.end.min(super::super::deadline(s)));
        let mut exit = None;
        let outcome = if declared.is_none() {
            "not-at-base"
        } else {
            if policy.is_some() {
                eprintln!(
                    "squeal code: node:test entry {}: prepare: {}",
                    squeal_json::to_string(&current["name"]),
                    args.join(" ")
                );
            }
            let mut cmd = std::process::Command::new(&args[0]);
            cmd.env_clear()
                .envs(&self.vars)
                .args(&args[1..])
                .current_dir(self.root.join(current["cwd"].as_str().unwrap_or(".")))
                .stdin(std::process::Stdio::null())
                .stdout(if policy.is_some() {
                    std::process::Stdio::from(std::io::stderr())
                } else {
                    std::process::Stdio::null()
                });
            if let Some(o) = current["env"].as_object() {
                for (k, v) in o.iter() {
                    if let Some(value) = v.as_str() {
                        cmd.env(k.to_string(), value);
                    }
                }
            }
            match super::super::bounded_exit(&mut cmd, until) {
                Ok(code) => {
                    exit = code;
                    if code == Some(0) { "passed" } else { "failed" }
                }
                Err(_) if Instant::now() >= until => "timed-out",
                Err(_) => "failed",
            }
        };
        if policy.is_some() && outcome == "timed-out" {
            let n = self.prepare_count;
            self.prepare_budget = until == self.end;
            let limit = if self.prepare_budget {
                format!("the budget (after {:.1} s)", start.elapsed().as_secs_f64())
            } else {
                format!(
                    "its timeoutSeconds, {}",
                    squeal_json::to_string(&prepare["timeoutSeconds"])
                )
            };
            let files = if n == 1 { "file does" } else { "files do" };
            eprintln!(
                "squeal code: node:test entry {}: prepare did not finish within {limit}: its {n} selected test {files} not run",
                squeal_json::to_string(&current["name"])
            );
        }
        reports.push(object!{"project"=>project,"command"=>args,"outcome"=>outcome,"exit"=>exit.map(i64::from),"durationMs"=>declared.is_some().then(||start.elapsed().as_millis() as i64),"notRun"=>Vec::<String>::new()});
        outcome == "passed"
    }
}

use super::*;
use crate::{
    remote_setup::{SetupAnswer, setup_refusal},
    tree::{Manifest, WRITE_BYTES, export_entries, export_writes, owner::TreeOwner},
    tree_wire::{HostCore, InstallAnswer, TreeAnswer, TreeEntry, TreeWrite},
};
use squeal_keys::js::is_js_whitespace;
use squeal_store::layout::worktree_id_of_real_path;
use squeal_wire::{HostStart, HostStarted, HostValues, Message, Method, RUNNER_HOST_PROTOCOL};

pub struct RemoteHost {
    pub node: JsString,
    pub git_version: Option<Option<JsString>>,
    pub commands: CommandsThere,
    pub started: HostStarted,
    pub(super) channel: Channel,
    pub(super) launch: Launch,
    pub(super) coverage: Coverage,
    pub(super) format: Option<ObjectFormat>,
    pub(super) policy: std::sync::Mutex<Value>,
}

pub fn start_remote_host(options: RemoteHostOptions) -> Result<RemoteHost> {
    let RemoteHostOptions {
        launch,
        options,
        commands,
        coverage,
        coverage_format,
        disk_check,
        event,
        policy,
    } = options;
    let (cli, ensured) = launch.ensure("a remote lane")?;
    let node = ensured.check.node;
    let mut line = JsString::from("Node ");
    line.push_js(&node);
    line.push_str(&format!(
        "; Squeal {BUNDLE_VERSION} {}",
        if ensured.copied { "copied" } else { "present" }
    ));
    launch.line(line);
    if let Some(check) = disk_check {
        check()?;
    }
    let mut looked = None;
    if launch.setup.is_none() {
        looked = Some(launch.look(&commands)?);
    }
    let mapped = coverage == Coverage::Remote;
    let policy = remote_policy(policy, coverage)?;
    // Each of these is an ssh connection of its own, so the folders are made
    // while the host connects (032-1032). It gets its first request after them.
    let channel = launch.open(&cli, event)?;
    let mut start = || {
        let there = options.get("process").is_some() || mapped && options.get("coverage").is_some();
        let tree = if there {
            launch.absolute()?
        } else {
            String::new()
        };
        let options = remote_adapter_options(&options, &tree, coverage)?;
        launch.prepare(&channel, || {
            if launch.setup.is_some() {
                looked = Some(launch.look(&commands)?);
            }
            Ok(())
        })?;
        let start = HostStart {
            protocol: RUNNER_HOST_PROTOCOL,
            version: BUNDLE_VERSION.into(),
            runner: launch.runner,
            options,
            policy: policy.clone(),
        };
        let Message::Request { args, .. } = start.request(0) else {
            unreachable!()
        };
        let value = channel.request(Method::Start, args, launch.deadlines.start_ms)?;
        let started = HostStarted::try_from(&value).or_else(|_| {
            let canonical = squeal_json::parse(&value.to_string()).map_err(WireError::Json)?;
            HostStarted::try_from(&canonical)
        })?;
        if started.protocol != RUNNER_HOST_PROTOCOL || started.version != BUNDLE_VERSION {
            return Err(Error::Other(format!(
                "refused Squeal {} (protocol {}), expected {BUNDLE_VERSION} (protocol {RUNNER_HOST_PROTOCOL})",
                started.version, started.protocol
            )));
        }
        Ok(started)
    };
    let started = match start() {
        Ok(v) => v,
        Err(e) => {
            let _ = channel.close();
            return Err(e);
        }
    };
    channel.state.started(launch.log.clone());
    Ok(RemoteHost {
        node,
        git_version: ensured.check.git,
        commands: looked.unwrap(),
        started,
        channel,
        launch,
        coverage,
        format: coverage_format.filter(|_| mapped),
        policy: policy.into(),
    })
}

pub(super) fn mib(bytes: usize) -> String {
    let tenths = (bytes * 10 + 524288) / 1048576;
    format!("{}.{} MiB", tenths / 10, tenths % 10)
}
pub(super) fn size(writes: &[TreeWrite]) -> usize {
    writes
        .iter()
        .flat_map(|w| &w.files)
        .map(|f| f.size as usize)
        .sum()
}

impl Launch {
    pub(crate) fn prepare(
        &self,
        ch: &Channel,
        prepared: impl FnOnce() -> Result<()>,
    ) -> Result<InstallAnswer> {
        let root = self.env.root();
        let owner = TreeOwner {
            worktree_id: worktree_id_of_real_path(
                root.to_str().ok_or("worktree root is not UTF-8")?,
            )
            .into(),
            sole: sole_tree(&self.places),
        };
        let receipt = self.export.begin();
        let mut sent = receipt.as_ref().map(|_| Manifest::default());
        let entries = export_entries(&self.env, sent.as_mut())?;
        let manifest = entries.iter().map(TreeEntry::json).collect::<Vec<_>>();
        let answer = ch.call(Method::Tree, vec![manifest.into(), owner.json()])?;
        let missing = TreeAnswer::from_json(&answer)?.missing;
        let paths = entries.into_iter().map(|e| e.path).collect::<Vec<_>>();
        let writes = export_writes(root, &missing, &paths, WRITE_BYTES, sent.as_mut());
        if let (Some(send), Some(sent)) = (receipt, sent) {
            let _ = send.send(sent.blobs);
        }
        self.write(ch, &writes)?;
        let wire = writes.iter().map(|w| w.gzip.len_utf16()).sum();
        self.line(format!(
            "tree of {} files, {} sent ({}, {} on the wire)",
            paths.len(),
            missing.len(),
            mib(size(&writes)),
            mib(wire)
        ));
        if let Some(path) = &self.setup {
            self.setup_tree(ch, path)?;
        }
        prepared()?;
        self.install(ch)
    }
    /// Each part has a limit of its own.
    pub(super) fn write(&self, ch: &Channel, writes: &[TreeWrite]) -> Result<()> {
        if writes.is_empty() {
            return Ok(());
        }
        self.open_calls.during(Step::Sending, || {
            for w in writes {
                ch.call(Method::Write, vec![w.json()])?;
            }
            Ok(())
        })
    }
    fn setup_tree(&self, ch: &Channel, path: &str) -> Result<()> {
        let args = vec![path.into()];
        let answer = self.open_calls.during(Step::Setup, || {
            ch.request(Method::Setup, args, self.deadlines.setup_ms)
        });
        let done = SetupAnswer::from_json(&answer?)?;
        if done.ran || done.failed.is_some() {
            let mut line = JsString::from(format!("remote.setup {path} ran ("));
            line.push_js(done.failed.as_ref().unwrap_or(&"exit code 0".into()));
            line.push_str(")");
            let mut output: Vec<_> = done.output.units().collect();
            while output
                .last()
                .is_some_and(|&u| char::from_u32(u.into()).is_some_and(is_js_whitespace))
            {
                output.pop();
            }
            if !output.is_empty() {
                line.push_str(":\n");
                line.push_js(&JsString::from_utf16(output));
            }
            self.line(line);
        }
        if done.failed.is_some() {
            return Err(Error::RemoteRefusal(setup_refusal(
                path,
                &self.target.destination,
                &done,
            )));
        }
        Ok(())
    }
    fn install(&self, ch: &Channel) -> Result<InstallAnswer> {
        let answer = self.open_calls.during(Step::Install, || {
            ch.request(Method::Install, vec![], self.deadlines.install_ms)
        });
        let done = InstallAnswer::from_json(&answer?)?;
        if done.ran || done.again {
            let mut line = JsString::from(if done.again {
                "installed again with "
            } else {
                "installed with "
            });
            line.push_js(done.command.as_ref().unwrap_or(&"null".into()));
            if done.again {
                line.push_str(": the install changed since it was made there");
            }
            self.line(line);
        }
        Ok(done)
    }
}
impl Channel {
    pub(crate) fn core(&self, allowlist: &[JsString]) -> Result<HostCore> {
        Ok(HostCore::from_json(
            &self.call(Method::CoreEnvironment, vec![allowlist.into()])?,
        )?)
    }
}
impl RemoteHost {
    pub fn values(&self) -> HostValues {
        self.channel
            .state
            .values
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(|| self.started.values.clone())
    }
    pub fn lost(&self) -> Option<&Error> {
        self.channel.state.lost()
    }
    pub fn install(&self) -> Result<InstallAnswer> {
        self.launch.install(&self.channel)
    }
    pub fn core_environment(&self, allowlist: &[JsString]) -> Result<HostCore> {
        self.channel.core(allowlist)
    }
    pub fn close(self) -> Result<()> {
        self.shutdown()
    }
    pub(crate) fn retire(&mut self, before: std::time::Instant) -> Result<()> {
        self.channel.retire(before)
    }
    pub(crate) fn shutdown(&self) -> Result<()> {
        self.channel.close()
    }
}

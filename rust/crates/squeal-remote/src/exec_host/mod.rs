//! A manual command's tree channel. No runner starts here: the CLI runs the
//! command on a separate SSH channel after the host has marked this tree dirty.
mod lanes;
use crate::{
    connect::{Launch, Result, channel::Channel},
    provider::SshTarget,
    settings::number,
};
pub use lanes::*;
use squeal_json::{JsString, Object, Value, object};
use squeal_wire::Method;
use std::sync::Arc;

pub struct ExecTree {
    pub tree_root: JsString,
    pub env_path: JsString,
    pub node_version: JsString,
    pub platform: JsString,
    channel: Channel,
}
impl ExecTree {
    pub fn sweep(&self) -> Result<f64> {
        let answer = self.channel.call(Method::SweepDirty, vec![])?;
        Ok(number(&answer["deleted"]).ok_or("expected sweepDirty deleted count")?)
    }
    pub fn close(self) -> Result<()> {
        self.channel.close()
    }
}

pub fn open_exec_tree(launch: &Launch) -> Result<ExecTree> {
    let (cli, _) = launch.ensure("squeal exec")?;
    let tree_root = format!("{}/root", launch.absolute()?).into();
    let channel = launch.open(&cli, Arc::new(|_| {}))?;
    let prepare = || -> Result<_> {
        launch.prepare(&channel, || Ok(()))?;
        channel.call(Method::MarkDirty, vec![])?;
        let env_path = channel
            .call(Method::EnvPath, vec![])?
            .as_js_str()
            .cloned()
            .ok_or("expected exec envPath")?;
        Ok((env_path, channel.core(&[])?))
    };
    match prepare() {
        Ok((env_path, core)) => Ok(ExecTree {
            tree_root,
            env_path,
            node_version: core.node_version,
            platform: core.platform,
            channel,
        }),
        Err(e) => {
            let _ = channel.close();
            Err(e)
        }
    }
}

/// The wire never carries the SSH process's environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecSshTarget {
    pub destination: String,
    pub args: Vec<String>,
    pub ssh: Option<String>,
}
pub fn wire_target(target: &SshTarget) -> Result<ExecSshTarget> {
    let ssh = target
        .ssh
        .as_ref()
        .map(|p| {
            p.to_str()
                .map(String::from)
                .ok_or("ssh program is not UTF-8")
        })
        .transpose()?;
    Ok(ExecSshTarget {
        destination: target.destination.clone(),
        args: target.args.clone(),
        ssh,
    })
}
impl ExecSshTarget {
    pub fn json(&self) -> Value {
        let mut o = Object::new();
        o.insert("destination", &self.destination);
        o.insert("args", &self.args);
        if let Some(ssh) = &self.ssh {
            o.insert("ssh", ssh);
        }
        o.into()
    }
}
#[derive(Debug)]
pub struct Placement {
    pub machine_id: JsString,
    pub pool: Option<JsString>,
    pub ssh: ExecSshTarget,
    pub tree_root: JsString,
    pub env_path: JsString,
    pub node_version: JsString,
    pub platform: JsString,
}
#[derive(Debug)]
pub enum ExecBeginOutcome {
    Remote(Box<Placement>),
    Local(JsString),
    Refused(JsString),
}
impl ExecBeginOutcome {
    pub fn json(&self) -> Value {
        match self {
            Self::Remote(p) => object! {
                "placement"=>"remote","machineId"=>&p.machine_id,"pool"=>p.pool.as_ref(),
                "ssh"=>p.ssh.json(),"treeRoot"=>&p.tree_root,"envPath"=>&p.env_path,
                "nodeVersion"=>&p.node_version,"platform"=>&p.platform,
            },
            Self::Local(reason) => object! {"placement"=>"local","reason"=>reason},
            Self::Refused(reason) => object! {"placement"=>"refused","reason"=>reason},
        }
    }
}
#[derive(Debug)]
pub enum ExecEndOutcome {
    Swept(f64),
    SweepFailed(JsString),
    None(JsString),
}
impl ExecEndOutcome {
    pub fn json(&self) -> Value {
        match self {
            Self::Swept(count) => object! {"kind"=>"swept","deleted"=>*count},
            Self::SweepFailed(error) => object! {"kind"=>"sweep-failed","error"=>error},
            Self::None(reason) => object! {"kind"=>"none","reason"=>reason},
        }
    }
}

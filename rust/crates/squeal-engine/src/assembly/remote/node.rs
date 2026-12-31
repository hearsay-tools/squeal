//! Which Node is here. The lanes compare a machine with it, and the keys of the
//! tests have it. It can move under a running daemon (032-1275): a session of
//! another version manager entry, a new `.node-version`, an upgrade.
use super::*;
use crate::keying::Identity;
use std::sync::mpsc::{self, Receiver, TryRecvError};

/// With the file that it runs, for an answer at rest (032-1264).
type Node = (MachineCore, Identity, Option<executable::Stamp>);
/// A runner host that started on another Node than its lanes have says so here.
pub(in crate::assembly) type Said = Arc<Mutex<Option<Node>>>;

#[derive(Default)]
pub(super) struct Look {
    /// The programs that answered.
    programs: Vec<executable::Executable>,
    asked: Option<(Vec<executable::Executable>, Receiver<io::Result<Node>>)>,
    /// A host said another Node, and no inventory has come since.
    handed: bool,
}

impl WorktreeEngine {
    /// Protocol 1 always builds an adapter during start. Use an inert node:test
    /// handshake that serves our private temp directory, never a project. Only
    /// its program starts in the project, as that of a host does: the entry of
    /// a version manager picks the Node by that folder.
    fn ask_node(&self) -> io::Result<impl FnOnce() -> io::Result<Node> + Send + 'static> {
        let env = &self.config.effective;
        let project = object! {
            "name"=>"identity", "include"=>squeal_json::array![],
            "env"=>object!{}, "argv"=>squeal_json::array![],
        };
        let launch = squeal_wire::Launch {
            program: env
                .session_node()
                .or(self.reg.env.session_node())
                .ok_or_else(|| io::Error::other("no registered remote transport Node"))?
                .into(),
            cli: self.reg.cli.clone(),
            env: env.vars().clone(),
            cwd: env.temp().into(),
            temp: env.temp().into(),
            nice: squeal_hosts::process::runner_nice(&self.config.loaded),
            sweeps: false,
        };
        let runner = squeal_wire::HostRunner::NodeTest;
        let mut launch = launch.command(runner).map_err(io::Error::other)?;
        launch.current_dir(self.reg.env.root());
        let (call, close) = (self.reg.call_timeout, self.reg.close_timeout);
        Ok(move || {
            let probe = squeal_wire::Client::start_as(
                launch,
                runner,
                object! {"childEnv"=>object!{},"process"=>object!{"project"=>project}},
                object! {},
                call,
                &AtomicBool::new(false),
            )
            .map_err(io::Error::other)?;
            let machine = MachineCore::try_from(&probe.started().host).map_err(io::Error::other)?;
            let identity = Identity::host(probe.started())?;
            let program = executable::running(probe.started().host.pid);
            probe.close(close).map_err(io::Error::other)?;
            Ok((machine, identity, program))
        })
    }

    pub(super) fn first_node(&mut self) -> io::Result<()> {
        self.remote.node.programs = self.config.session_programs();
        let node = self.ask_node()?()?;
        self.has_node(node);
        Ok(())
    }

    fn has_node(&mut self, (machine, identity, program): Node) {
        // With a machine, perhaps no other Node ever starts here.
        self.program = program;
        *self.remote.machine.lock().unwrap() = machine;
        self.remote.identity = Some(identity);
        self.remote.prepared.clear();
    }

    /// Before a host starts: false while a program that moved is asked which
    /// Node it is. No lane may compare with the one from before, or a machine
    /// that still has that one would pass for this one.
    pub(in crate::assembly) fn node_is_known(&mut self) -> io::Result<bool> {
        if self.remote.handle.is_none() || self.remote.identity.is_none() {
            return Ok(true);
        }
        if let Some((_, answer)) = &self.remote.node.asked {
            let answer = match answer.try_recv() {
                Err(TryRecvError::Empty) => return Ok(false),
                Err(TryRecvError::Disconnected) => Err(io::Error::other("Node did not answer")),
                Ok(answer) => answer,
            };
            let (programs, _) = self.remote.node.asked.take().unwrap();
            self.has_node(answer?);
            self.remote.node.programs = programs;
        }
        let programs = self.config.session_programs();
        if programs == self.remote.node.programs {
            return Ok(true);
        }
        let ask = self.ask_node()?;
        let (send, answer) = mpsc::channel();
        std::thread::Builder::new()
            .name("which-node".into())
            .spawn(move || drop(send.send(ask())))?;
        self.remote.node.asked = Some((programs, answer));
        Ok(false)
    }

    /// The program is the same one and starts another Node, as the entry of a
    /// version manager does. One start more for each move. A second one without
    /// an inventory between them is an error, and waits as any other does.
    pub(in crate::assembly) fn take_node_over(&mut self) -> io::Result<bool> {
        let Some(node) = self.remote.said.lock().unwrap().take() else {
            return Ok(false);
        };
        // From a host of before the last one.
        if *self.remote.machine.lock().unwrap() == node.0 {
            return Ok(false);
        }
        self.has_node(node);
        self.node_moved();
        if std::mem::replace(&mut self.remote.node.handed, true) {
            return Err(io::Error::other("Node here is another one at each start"));
        }
        Ok(true)
    }

    pub(in crate::assembly) fn node_lists(&mut self) {
        self.remote.node.handed = false;
    }
}

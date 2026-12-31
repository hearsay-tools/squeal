//! `split_route` for the keys: they are made before any run asks for a file.
use super::*;
use crate::places::{Places, globs, known, placed, text};

impl Lane {
    /// The session says what stands on the machine. Without one it is as the last
    /// session left it.
    pub(super) fn places(&self, session: Option<&Session>) -> Places {
        let policy = (self.o.policy)();
        let (root, lanes) = (self.o.env.root(), &self.o.config.lanes);
        let kept = self.state.lock().unwrap().placed.clone();
        let kept = kept.or_else(|| (self.o.kept_places)());
        let mut places = known(kept.as_deref(), root, lanes, &policy);
        let Some(session) = session else {
            return places;
        };
        let core = session.core.lock().unwrap();
        let settings = core.as_ref().and_then(|c| c["gitSettings"].as_str());
        // `other` stands for more than one text.
        let settings = settings.filter(|said| *said != "other");
        places.settings = settings.map(Into::into);
        drop(core);
        let commands = &RemotePolicy::from(&policy).commands;
        places.either = command_route(commands, Some(&*session.commands), self.target()).globs;
        if !(self.o.share.as_ref()).is_some_and(|share| share.manages_git()) {
            places.either.extend(globs(&policy, "needsRepository"));
        }
        let mut state = self.state.lock().unwrap();
        for file in state.failed.iter().chain(&state.also_here) {
            if let Some(path) = file["path"].as_js_str()
                && !places.files.contains(path)
            {
                places.files.push(path.clone());
            }
        }
        let places = placed(places, lanes, &policy);
        let now = text(&places, root, &policy);
        state.placed = Some(now.clone());
        drop(state);
        if kept.as_ref() != Some(&now) {
            (self.o.keep_places)(now);
        }
        places
    }
    /// The machine cannot run them, whatever its state. So each run is here.
    pub(super) fn runs_here(&self, files: &[Value]) {
        let mut state = self.state.lock().unwrap();
        for file in files {
            if !contains(&state.also_here, file) {
                state.also_here.push(file.clone());
            }
        }
    }
}

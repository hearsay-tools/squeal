use super::*;
impl Call {
    fn next(&self, s: &Comparison) -> Value {
        if self.args.active || s.failure.is_some() || s.changed.is_some() {
            return Value::Null;
        }
        let missing: Vec<_> =
            s.at.selected
                .iter()
                .filter(|f| {
                    s.at.states
                        .get(*f)
                        .is_some_and(|s| s["state"] == "no result")
                        && !s.at.refused.contains(&f.path)
                })
                .collect();
        let all = missing.len();
        if all == 0 {
            return Value::Null;
        }
        let selected = missing
            .iter()
            .filter(|f| s.at.affected.contains(**f) || self.paths.contains(&f.path))
            .copied()
            .collect::<Vec<_>>();
        let step = |files: &[&File], flag: &str| object! {"command"=>format!("{} --run{flag}",self.args.command()),"files"=>files.len() as i64,"seconds"=>estimate::next(self,files)};
        object! {"run"=>(!selected.is_empty()).then(||step(&selected,"")),"allMissing"=>(all>selected.len()).then(||step(&missing," --all-missing"))}
    }
    fn at_state(&self, s: &Comparison, f: &File) -> Value {
        if !self.blobs.contains_key(&f.path) {
            return object! {"state"=>"absent"};
        }
        if let Some(e) = &s.failure {
            return undetermined(e);
        }
        if let Some((path, by)) = &s.changed {
            let why = match *by {
                "git" => format!("git's checkout rules changed {path}"),
                "run" => format!("a test of an earlier batch changed {path}"),
                _ => format!("install changed the checkout: {path}"),
            };
            return object! {"state"=>"not comparable","reason"=>why};
        }
        if let Some(v) = s.at.states.get(f) {
            return v.clone();
        }
        let at = self.short();
        if self.args.active {
            let side = &s.run["commit"];
            if let Some(problem) = side["problem"].as_str() {
                if side["tree"].is_null() {
                    return undetermined(problem);
                }
                return object! {"state"=>"not run","reason"=>"setup","setup"=>problem};
            }
            if !side["setup"].is_null() {
                return object! {"state"=>"no result","key"=>"","pending"=>"setting up"};
            }
            if side["tree"].is_null() {
                return undetermined(&format!("no commit daemon serves {at}"));
            }
            return undetermined(&format!(
                "its commit daemon lists no such test file at {at}"
            ));
        }
        undetermined(&format!("no runner lists it at {at}"))
    }
    fn now_state(&self, s: &Comparison, f: &File) -> Value {
        if let Some(v) = s.now.states.get(f) {
            return v.clone();
        }
        if !self.root.join(&f.path).exists() {
            return object! {"state"=>"absent"};
        }
        match text(&s.source["kind"]) {
            "unserved" => undetermined(text(&s.source["why"])),
            "setting up" => object! {"state"=>"no result","key"=>"","pending"=>"setting up"},
            "daemon" => undetermined("the daemon lists no such test file"),
            _ => undetermined("no runner lists it"),
        }
    }
    pub(super) fn report(&self, s: Comparison, cwd: &Path) -> Result<(Value, u8), String> {
        let mut refs: Vec<_> = s.now.selected.union(&s.at.selected).cloned().collect();
        let mut unmatched = vec![];
        let unread = matches!(s.source["kind"].as_str(), Some("unserved" | "setting up"));
        for path in &self.paths {
            if refs.iter().any(|f| selects(path, &f.path))
                || s.now.readers.contains(path)
                || s.at.readers.contains(path)
            {
                continue;
            }
            if s.failure.is_none()
                && !unread
                && (self.root.join(path).exists()
                    || self.blobs.contains_key(path)
                    || self.blobs.contains_key(&format!("{path}/")))
            {
                unmatched.push(path.clone())
            } else {
                refs.push(File::new("", path))
            }
        }
        refs.sort_by(|x, y| {
            compare_utf16(&x.path, &y.path).then_with(|| compare_utf16(&x.project, &y.project))
        });
        let mut files = vec![];
        let mut counts = [0i64; 4];
        let mut fixed = 0i64;
        let mut excepted = vec![];
        let changes = ["pass -> fail", "fail -> pass", "unchanged", "unknown"];
        for f in refs {
            let at = self.at_state(&s, &f);
            let now = self.now_state(&s, &f);
            let i = if !known(&at) || !known(&now) {
                3
            } else if at["state"] == now["state"] {
                2
            } else if at["state"] == "pass" {
                0
            } else {
                1
            };
            counts[i] += 1;
            if at["notSelected"].as_bool() == Some(true) {
                if at["closure"] == "complete" {
                    fixed += 1
                } else {
                    excepted.push(object!{"project"=>&f.project,"path"=>&f.path,"closure"=>at["closure"].clone()})
                }
            }
            let new = at["state"] == "absent" && now["state"] != "absent";
            let mut file = object! {"project"=>f.project,"path"=>&f.path,"change"=>changes[i],"at"=>at,"now"=>now};
            if new {
                set(
                    &mut file,
                    "proof",
                    format!(
                        "squeal proof {} --base {}",
                        crate::code::path_word(cwd, &self.root, &f.path),
                        self.short()
                    ),
                )
            }
            files.push(file);
        }
        let code = if counts[3] > 0
            || !unmatched.is_empty()
            || unread
            || s.failure.is_some()
            || files.is_empty() && !s.run["commit"]["problem"].is_null()
            || !s.run["commit"]["setup"].is_null()
        {
            3
        } else {
            0
        };
        let counts = Value::Object(changes.into_iter().zip(counts).collect());
        let head = git(&self.root, &["rev-parse", "--verify", "HEAD"]).ok();
        let dirty = !git(
            &self.root,
            &[
                "status",
                "--porcelain=v1",
                "-z",
                "--untracked-files=normal",
                "--ignore-submodules=all",
            ],
        )?
        .is_empty();
        let scope=(!self.paths.is_empty()).then(||object!{"paths"=>&self.args.paths,"files"=>files.len() as i64,"selects"=>s.selects,"command"=>self.args.wide()});
        let next = self.next(&s);
        let value = object! {
            "version"=>"squeal-status-at/2","commit"=>&self.commit,"commitTime"=>squeal_zone::iso::iso_string(self.time).map_err(|_|"invalid commit time")?,
            "head"=>head,"dirty"=>dirty,"now"=>s.source,"checkoutMs"=>s.checkout,"inputCheckMs"=>s.checked,
            "changed"=>s.changed.as_ref().map(|p|p.0.as_str()),"changedBy"=>s.changed.map(|p|p.1),"failure"=>s.failure,"counts"=>counts,
            "notSelected"=>object!{"files"=>fixed,"excepted"=>excepted},"unmatched"=>unmatched,"scope"=>scope,"run"=>s.run,"next"=>next,"files"=>files
        };
        Ok((value, code))
    }
}

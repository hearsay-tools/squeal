import sys, pathlib
E, S = "rust/crates/squeal-engine/src/assembly/", "rust/crates/squeal-scheduler/src/"
M = {  # name: (commit, file, old, new)
 "none": None,
 "aside-not-barred": ("48eca1c", E+"first/aside.rs", "f.barred.extend(barred.map(|(id, _)| *id));", "drop(barred.map(|(id, _)| *id));"),
 "aside-answers-first-part": ("48eca1c", E+"first/aside.rs", "            f.barred.extend(again);\n", "            drop(again);\n"),
 "aside-answers-retry": ("48eca1c", E+"first/aside.rs", "if files.contains(file) {\n                    f.barred.insert(id);", "if files.contains(file) {\n                    _ = id;"),
 "aside-for-ever": ("48eca1c", E+"first/aside.rs", "self.waited > LISTINGS;", "self.waited > LISTINGS && self.waited == 0;"),
 "aside-run-lost": ("48eca1c", S+"aside.rs", "        self.flights.append(&mut self.waiting);\n", "        self.waiting.clear();\n"),
 "place-never-back": ("47bf987", E+"first/aside.rs", "f.left_place = true;", "f.left_place = false;"),
 "place-taken-again": ("47bf987", E+"plan.rs", "for_each(|f| f.aside = false);", "for_each(|f| { f.left_place &= !f.aside; f.aside = false });"),
 "cut-keeps-front": ("098c0f1", S+"runs.rs", "refused && whole && entry.phase", "refused && (whole || true) && entry.phase"),
 "refused-loses-front": ("098c0f1", S+"runs.rs", "let again = refused && whole", "let again = false && refused && whole"),
 "cut-counts": ("a3e19b3", S+"rest.rs", "self.spared < SPARED && !self.by_names", "self.spared > SPARED && !self.by_names"),
 "cut-never-counts": ("a3e19b3", S+"rest.rs", "const SPARED: u8 = 6;", "const SPARED: u8 = 255;"),
 "no-wait-for-cut": ("6170a31", E+"drive.rs", "busy |= self.state == State::Dirty", "busy |= false && self.state == State::Dirty"),
 "wait-for-cut-for-ever": ("6170a31", E+"run/flight.rs", "const CUT_ENDS_MS: u64 = 2_000;", "const CUT_ENDS_MS: u64 = 2_000_000;"),
 "empty-cut-drops-walks": ("bfa03da", E+"run/poll.rs", "(!self.completions().is_empty() || self.stopped())", "!self.completions().is_empty()"),
 "never-long": ("d6fee74", E+"first/needed.rs", "long.saturating_sub(own) > self.reg.long_listing", "long.saturating_sub(own) > self.reg.long_listing && own > long"),
 "nearly-all-twice": ("d6fee74", E+"first/needed.rs", "long.saturating_sub(own) >", "long.saturating_sub(own * 0) >"),
 "rest-forgets-the-edit": ("d6fee74", E+"first.rs", "        self.first.affected.extend(left);\n", "        drop(left.collect::<Vec<_>>());\n"),
 "folder-rule-for-files": ("2aa16f2", E+"scan/cache.rs", "filter(|(f, c)| !ends(f, c, &paths));", "filter(|(f, _)| !paths.contains(f.path.as_str()));"),
 "folder-makes-wide": ("2aa16f2", E+"scan/cache.rs", "        let left = self.closures.iter()", "        if changes.is_empty() { return 0; }\n        let left = self.closures.iter()"),
}
if len(sys.argv) == 1:
    import json; print(json.dumps(list(M)))
elif M[sys.argv[1]]:
    c, f, a, b = M[sys.argv[1]]
    p = pathlib.Path(f); s = p.read_text(); assert s.count(a) == 1, (sys.argv[1], s.count(a)); p.write_text(s.replace(a, b))

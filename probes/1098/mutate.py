"""usage: mutate.py NAME, from the root of the repository. Every edit must match exactly once."""
import sys
D = 'rust/crates/squeal-daemon/src/'
H, M, V, S, P = D + 'registration/handle.rs', D + 'registration/handle/mailbox.rs', D + 'registration/drive.rs', D + 'service/supervise.rs', D + 'hook_presence/mod.rs'
PAUSE = '''
/// Review probe only.
pub(crate) fn probe_pause(at: &str, root: &str) {
    // The daemon gets no environment. Its last argument is <home>/repo/.git.
    let Some(git) = std::env::args().last() else { return };
    let Some(home) = std::path::Path::new(&git).ancestors().nth(2) else { return };
    let Ok(ms) = std::fs::read_to_string(home.join(format!("pause.{at}"))) else { return };
    let _ = std::fs::remove_file(home.join(format!("pause.{at}")));
    let _ = std::fs::write(home.join(format!("at.{at}.tmp")), root);
    let _ = std::fs::rename(home.join(format!("at.{at}.tmp")), home.join(format!("at.{at}")));
    std::thread::sleep(Duration::from_millis(ms.trim().parse().unwrap_or(0)));
}
'''
GUARD = '''            if Arc::strong_count(engine) != 1 || engine.answering() {
                continue;
            }
'''
E = {
 'no-owe-look': [(V, '                        j.owe_look()?;\n', '')],
 'no-guards': [(S, GUARD, '')],
 'no-strong-count': [(S, 'Arc::strong_count(engine) != 1 || engine.answering()', 'engine.answering()')],
 'no-answering': [(S, 'Arc::strong_count(engine) != 1 || engine.answering()', 'Arc::strong_count(engine) != 1')],
 'no-unfinished': [(M, '} else if !j.engine().has_unfinished_work() {', '} else if true || j.engine().has_unfinished_work() {')],
 'resumable-always': [(P, '''    if Reading::validated(scratch, root, now, end)?.decision() != Decision::Open {
        return Ok(false);
    }
''', '    let _ = Reading::validated(scratch, root, now, end)?.decision();\n    if now >= 0 {\n        return Ok(true);\n    }\n')],
 'none': [],
 'pause': [
  (D + 'registration/mod.rs', 'pub(crate) use handle::SLOW;', 'pub(crate) use handle::{SLOW, probe_pause};'),
  (H, 'struct Shared {\n    rest:', PAUSE + '\nstruct Shared {\n    rest:'),
  (S, '            match engine.handle.take_rest() {', '            if engine.handle.probe_offered() {\n                crate::registration::probe_pause("p0", engine.settings.root.to_str().unwrap());\n            }\n            match engine.handle.take_rest() {'),
  (H, '    /// Called under the registry lock. None: not resting.', '    pub(crate) fn probe_offered(&self) -> bool {\n        matches!(*self.0.shared.rest.lock().unwrap(), Rest::Offered)\n    }\n    /// Called under the registry lock. None: not resting.'),
  (M, '        let call = self.rest(inputs, at_most);\n        let mut state = state.lock().unwrap();', '        let call = self.rest(inputs, at_most);\n        if matches!(*state.lock().unwrap(), Rest::Offered) {\n            probe_pause("p1", j.engine().worktree());\n        }\n        let mut state = state.lock().unwrap();'),
  (V, '                        j.owe_look()?;\n', '                        probe_pause("p2", j.engine().worktree());\n                        j.owe_look()?;\n                        probe_pause("p3", j.engine().worktree());\n'),
 ],
}
for path, old, new in E[sys.argv[1]]:
    t = open(path).read(); assert t.count(old) == 1, (path, old, t.count(old)); open(path, 'w').write(t.replace(old, new))
print('applied', sys.argv[1])

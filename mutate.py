from pathlib import Path
p=Path('rust/crates/squeal-engine/src/outcomes/doubt.rs');s=p.read_text();assert 'if failed.contains(&file)' in s;p.write_text(s.replace('if failed.contains(&file)','if (failed.contains(&file) || row.get("rewritten").is_some())'))
p=p.with_name('mod.rs');s=p.read_text();assert 'if decision == Decision::Accepted && fails {' in s;p.write_text(s.replace('if decision == Decision::Accepted && fails {','''if decision == Decision::Accepted && !fails {
                        told.decision = Decision::Accepted;
                        told.key.clone_from(&now.key);
                        told.compare(previous, None, &self.roots);
                        out = told;
                    } else if decision == Decision::Accepted && fails {'''))

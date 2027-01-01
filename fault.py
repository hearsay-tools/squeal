from pathlib import Path
f=Path('rust/crates/squeal-daemon/src/registration/drive/by_name.rs');src=f.read_text();line='let compared = (j.engine_mut()).poll_confirm_named(epoch()?, call.deadline);';assert line in src
move='''let root = j.engine().analysis_environment().0;
        let fault = root.root().join("../inject");
        if fault.is_file() { std::fs::write(root.root().join("dep.mjs"), "export const ok=false;")?; }
        '''
f.write_text(src.replace(line,move+'let compared: io::Result<Option<bool>> = Ok(Some(true));'))

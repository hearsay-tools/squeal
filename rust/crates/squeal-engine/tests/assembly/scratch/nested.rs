//! 032-1136. Stable's written-directory bound in an ignored directory.
use super::*;

const PARENT: &str = "fs.mkdirSync('.tmp/nested',{recursive:true});";
const WRITE: &str = "fs.writeFileSync(d+'/out','mine');read(d+'/out','mine');";
const END: &str = "fs.rmSync(d,{recursive:true});";

fn nested(body: &str, save: bool) {
    let t = Scratch::new("nested");
    let mut e = start(&t, ".tmp/\n", &[], &[".tmp/nested/old"], body);
    if save {
        saves(&mut e);
    } else {
        gives_up(&mut e, "");
    }
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn fresh_subdirectory() {
    nested(
        &[
            PARENT,
            "const d=fs.mkdtempSync('.tmp/nested/s-');",
            WRITE,
            END,
        ]
        .concat(),
        true,
    );
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn fixed_output_below_a_written_directory() {
    nested(&[PARENT, "const d='.tmp/nested';", WRITE].concat(), true);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_earlier_look_at_the_numbered_directory_still_counts() {
    nested(&[PARENT, "const d='.tmp/nested/1';if(fs.existsSync(d))throw Error('found');fs.mkdirSync(d,{recursive:true});", WRITE, END].concat(), false);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_load_is_not_proof_of_the_bytes_read() {
    nested(
        "const d='.tmp/nested';fs.writeFileSync(d+'/f.cjs','module.exports=1');const {createRequire}=await import('node:module');if(createRequire(import.meta.url)('./'+d+'/f.cjs')!==1)throw Error('wrong');",
        false,
    );
}

const START: &str = "fs.mkdirSync('.tmp/nested',{recursive:true});const d=fs.mkdtempSync('.tmp/nested/s-');const f=d+'/out';";
const FIXED: &str =
    "fs.mkdirSync('.tmp/nested/s',{recursive:true});const d='.tmp/nested/s';const f=d+'/out';";
const PUT: &str = "fs.writeFileSync(f,'mine');";
const READ: &str = "fs.readFileSync(f,'utf8');";

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn creation_alone_does_not_prove_a_read_or_erase_an_earlier_input() {
    let overwrite = r#"execFileSync('/bin/sh',['-c','printf other > "$1"','sh',f]);"#;
    for (start_with, before, between) in [
        (FIXED, "", overwrite),
        (FIXED, "fs.existsSync(f);", ""),
        (START, "fs.readdirSync('.tmp/nested');", ""),
        (
            START,
            "read('.tmp/nested/old','old');fs.writeFileSync('.tmp/nested/old','old');",
            "",
        ),
    ] {
        let t = Scratch::new("unproven");
        let body = [start_with, before, PUT, between, READ, END].concat();
        let mut e = start(&t, ".tmp/\n", &[], &[".tmp/nested/old"], &body);
        gives_up(&mut e, "inputs changed during 3 runs in a row");
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn no_proof_through_a_symlink() {
    let t = Scratch::new("through-link");
    let body = [START, PUT, READ, END].concat();
    project(&t, ".tmp/\n", &[], &[".tmp/target/old"], &body);
    std::os::unix::fs::symlink("target", t.0.join("repo/.tmp/nested")).unwrap();
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    gives_up(&mut e, "inputs changed during 3 runs in a row");
    e.shutdown().unwrap();
}

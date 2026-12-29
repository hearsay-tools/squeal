//! 032-1136. Stable's written-directory bound in an ignored directory.
use super::*;

const PARENT: &str = "fs.mkdirSync('.tmp/nested',{recursive:true});";
const WRITE: &str = "fs.writeFileSync(d+'/out','mine');read(d+'/out','mine');";
const END: &str = "fs.rmSync(d,{recursive:true});";

fn nested(body: &str) {
    let t = Scratch::new("nested");
    let mut e = start(&t, ".tmp/\n", &[], &[".tmp/nested/old"], body);
    saves(&mut e);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn fresh_subdirectory() {
    nested(&[PARENT, "const d=fs.mkdtempSync('.tmp/nested/s-');", WRITE, END].concat());
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn fixed_output_below_a_written_directory() {
    nested(&[PARENT, "const d='.tmp/nested';", WRITE].concat());
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn numbered_subdirectory() {
    nested(&[PARENT, "const d='.tmp/nested/1';if(fs.existsSync(d))throw Error('found');fs.mkdirSync(d,{recursive:true});", WRITE, END].concat());
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_generated_module_left_behind() {
    nested("const d=fs.mkdtempSync('.tmp/gen-');fs.writeFileSync(d+'/f.cjs','module.exports=1');const {createRequire}=await import('node:module');if(createRequire(import.meta.url)('./'+d+'/f.cjs')!==1)throw Error('wrong');");
}

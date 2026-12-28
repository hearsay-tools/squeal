//! The final files, run in a new Vitest process, decide what is current.
use super::*;

fn plain(t: &Scratch, want: Outcome) {
    let run = Command::new(std::env::var_os("SQUEAL_NODE").unwrap())
        .current_dir(t.0.join("repo"))
        .env("HOME", &t.0)
        .arg(t.0.join("node_modules/vitest/vitest.mjs"))
        .args(["run", "--reporter=json", "--outputFile=../answer.json"])
        .output()
        .unwrap();
    let results = fs::read_to_string(t.0.join("answer.json")).unwrap();
    let word = if want == Outcome::Pass {
        "passed"
    } else {
        "failed"
    };
    assert!(
        results.contains(&format!(r#""status":"{word}""#)),
        "{run:?}"
    );
    assert_eq!(run.status.success(), want == Outcome::Pass);
}

/// The host is either in createVitest after reading B, or running a test
/// with A already loaded. The file is ignored. Always wait for a real
/// revision before taking back a change during the test.
fn change(starting: bool, restore: bool) {
    let t = project("env-race", "vitest", FORMS[0]);
    let a = "VITE_WORD=none\n";
    let b = "VITE_WORD=other\n";
    t.write(".env.local", if starting { b } else { a });
    let pause = format!(
        "fs.writeFileSync('{0}/began',''); for(let i=0;i<500&&!fs.existsSync('{0}/go');++i)await new Promise(r=>setTimeout(r,10));",
        t.0.display()
    );
    if starting {
        t.write("vitest.config.mjs", &format!("import fs from 'node:fs'; import {{loadEnv}} from 'vite';export default async ({{mode}})=>{{const env=loadEnv(mode,process.cwd(),'');{pause}return {{test:{{include:['*.spec.mjs'],env}}}}}}"));
        t.write("a.spec.mjs", &spec("process.env.VITE_WORD"));
    } else {
        t.write("a.spec.mjs", &format!("import fs from 'node:fs';import {{it,expect}} from 'vitest';it('v',async()=>{{{pause}expect(import.meta.env.VITE_WORD).toBe('none')}})"));
    }
    let mut live = Live::start(&t);
    until(|| {
        live.step();
        t.0.join("began").exists()
    });
    if starting {
        t.write(".env.local", a);
    } else {
        for bytes in if restore { vec![b, a] } else { vec![b] } {
            let before = live.0.status().revision;
            t.write(".env.local", bytes);
            until(|| {
                live.step();
                live.0.status().revision > before
            });
        }
    }
    fs::write(t.0.join("go"), "").unwrap();
    let want = if restore {
        Outcome::Pass
    } else {
        Outcome::Fail
    };
    if !starting && restore {
        let mut batch = None;
        until(|| {
            batch = live.step();
            batch.is_some()
        });
        assert_eq!(batch.unwrap().files[0].decision, Decision::Accepted);
    }
    live.ends(&want);
    live.0.shutdown().unwrap();
    plain(&t, want);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn loaded_during_start() {
    change(true, true);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn edited_then_restored() {
    change(false, true);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn edited_and_left() {
    change(false, false);
}

/// The loader is an external package: a second createVitest in the same
/// process does not import it again. Pause at a real config hook, not a timer.
fn cached_package(phase: &str) {
    let t = project("env-package", "vitest", FORMS[2]);
    let a = "OPT=good\n";
    t.write(".env.local", a);
    t.write("node_modules/words/load.js", "import {readFileSync} from 'node:fs'; import {parseEnv} from 'node:util'; Object.assign(process.env,parseEnv(readFileSync('.env.local','utf8')));");
    t.write(
        "a.spec.mjs",
        "import {expect,it} from 'vitest';it('v',()=>expect(process.env.OPT).toBe('good'));",
    );
    let config = |pause: &str| {
        format!(
            r#"
import 'words/load'; import fs from 'node:fs'; import {{ loadEnv }} from 'vite';
const dir = '{}';
async function stop(phase) {{
  if (phase !== '{pause}') return;
  fs.appendFileSync(dir+'/began',process.pid+'\n');
  for(let i=0;i<500&&!fs.existsSync(dir+'/go');++i)await new Promise(r=>setTimeout(r,10));
}}
export default async ({{mode}}) => {{
  await stop('create'); loadEnv(mode,process.cwd(),''); await stop('loaded');
  return {{plugins:[{{name:'pause',configResolved:()=>stop('resolved')}}],
    test:{{include:['*.spec.mjs'],env:{{OPT:process.env.OPT}}}}}};
}};"#,
            t.0.display()
        )
    };
    let warm = phase == "create";
    t.write("vitest.config.mjs", &config(if warm { "" } else { phase }));
    let mut live = Live::start(&t);
    if warm {
        live.ends(&Outcome::Pass);
        t.write("vitest.config.mjs", &config(phase));
    }
    let began = t.0.join("began");
    until(|| {
        live.step();
        began.exists()
    });
    t.write(".env.local", "OPT=bad\n");
    std::thread::sleep(Duration::from_millis(35));
    t.write(".env.local", a);
    fs::write(t.0.join("go"), "").unwrap();
    until(|| {
        live.step();
        let c = live.0.control();
        c.ready && !c.running && live.0.status().files.iter().any(|f| f.current)
    });
    let got = live.0.status().files[0].known.as_ref().unwrap().states[0].outcome;
    live.0.shutdown().unwrap();
    let pids = fs::read_to_string(began).unwrap();
    plain(&t, Outcome::Pass);
    assert_eq!(got, Outcome::Pass, "{phase}: hosts {pids:?}");
    assert_ne!(
        pids.lines().next(),
        pids.lines().next_back(),
        "{phase}: {pids:?}"
    );
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn cached_at_create() {
    cached_package("create");
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn cached_after_load_env() {
    cached_package("loaded");
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn cached_at_config_resolved() {
    cached_package("resolved");
}

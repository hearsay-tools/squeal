//! The real private JS socket client, not the package entry or a simulated greeting.
use super::{
    Live, Pair,
    command::{Call, Sink},
    debt, empty_start, fixture,
    layout::home,
    lost_live, remaining,
};
use squeal_daemon::{VERSION, consumers::Pin};
use squeal_hooks::Harness::{self, Antigravity, OpenCode, Pi};
use squeal_json::{Value, array, object, parse, to_string};
use std::{path::Path, process::Command};

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn private_shim_bindings_on_both_roots() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        lost_live(
            pair,
            1,
            Antigravity,
            "session-start",
            object! {
                "cwd"=>pair.roots[1].name(), "conversationId"=>"conversation",
                "hookEventName"=>"SessionStart"
            },
        );
        let anti = debt(
            pair,
            &pair.key(1, "conversation", "main"),
            Antigravity,
            true,
            false,
        );
        pair.bind(&d, 1);
        pair.produced(&d, 1, 0, 0);
        let pi = pair.shim_facts(&d, 0, Pi, "p", "main");
        let oc = pair.shim_facts(&d, 1, OpenCode, "o", "main");
        let first = open(pair, 0, Pi, &pi);
        let second = open(pair, 1, OpenCode, &oc);
        remaining(pair, 3);
        close(pair, 0, &pi, &first);
        assert!(debt(pair, second.key(), OpenCode, false, true) == second);
        close(pair, 1, &oc, &second);
        remaining(pair, 1);
        assert!(debt(pair, anti.key(), Antigravity, true, false) == anti);
        pair.shutdown(d);
    });
}

impl Pair<'_> {
    // Never derive identity or endpoint from payload cwd or the current process environment.
    pub fn shim_facts(
        &self,
        d: &Live,
        i: usize,
        host: Harness,
        session: &str,
        agent: &str,
    ) -> Value {
        assert!(host == OpenCode || (host == Pi && agent == "main"));
        let root = &self.roots[i];
        self.scratch.validate_root(&root.path).unwrap();
        root.snapshot(&d.server, "status"); // verify both pins, never implicitly register
        object! {
            "endpoint"=>self.scratch.socket().unwrap().to_str().unwrap(),
            "clone"=>self.scratch.clone_id(), "version"=>VERSION,
            "server"=>&d.server.id, "registration"=>&root.reg,
            "root"=>root.name(), "harness"=>host.name(), "session"=>session, "agent"=>agent,
            "process"=>array![i64::from(std::process::id())], "command"=>"squeal", "skill"=>Value::Null
        }
    }

    pub fn js(&self, i: usize, script: &str, input: &Value) -> Value {
        let r = &self.roots[i];
        let shims = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../shims")
            .canonicalize()
            .unwrap();
        let output = Call::spawn(
            Command::new(&r.node)
                .current_dir(&r.path)
                .args(["--input-type=module", "--eval", script])
                .arg(&shims),
            &to_string(input),
            Sink::Capture,
            Some(&home(r)),
        )
        .finish();
        assert_eq!(output.code, 0, "shim probe");
        assert!(output.err.is_empty());
        parse(&output.out.unwrap()).expect("shim result")
    }
}

const LIFECYCLE: &str = r#"
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
const { createClient } = await import(pathToFileURL(process.argv[1] + '/client/index.mjs'));
const [facts, generation] = JSON.parse(readFileSync(0,'utf8'));
const client = createClient(facts);
const by = Date.now() + 2000;
const origin = facts.harness === 'pi' ? ['start','startup'] : ['register'];
const result = generation === null ? await client.open(origin,{by})
    : await client.end('endSession',{by,generation});
process.stdout.write(JSON.stringify(result));
"#;

fn open(pair: &Pair<'_>, i: usize, h: Harness, facts: &Value) -> Pin {
    let answer = pair.js(i, LIFECYCLE, &array![facts.clone(), Value::Null]);
    assert_eq!(answer["kind"], "opened");
    let key = pair.key(i, facts["session"].as_str().unwrap(), "main");
    let pin = debt(pair, &key, h, false, true);
    assert_eq!(answer["generation"], pin.generation().0.as_str());
    pin
}

fn close(pair: &Pair<'_>, i: usize, facts: &Value, pin: &Pin) {
    let answer = pair.js(i, LIFECYCLE, &array![facts.clone(), &pin.generation().0]);
    assert_eq!(answer, object! {"kind"=>"ended","count"=>1});
}

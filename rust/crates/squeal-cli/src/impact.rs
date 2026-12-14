//! `squeal impact` and its hidden `reach` alias.
use crate::Io;
use squeal_impact::{Options, USAGE, format_report, report};
use squeal_json::{Value, to_string_pretty};

const DEPRECATED: &str =
    "squeal reach is deprecated: use squeal impact, which gives the same answer.";
const HELP: &str = r#"Usage:
  squeal impact [<path>...] [--cut <from>[:<to>] ...] [--without-input <glob> ...]
                [--group <name>=<moment> ...] [--limit <n>] [--offset <n>] [--json]
                                What edits re-run, from the stores, with no daemon
                                and no test run: every route of each (file, test
                                file) pair kept, the window's re-run seconds by
                                test group and by route, the exact cuts that would
                                save most (import edges, import nodes, declared
                                inputs), the files by the seconds the window's edits
                                re-ran, each with its coverage split; paths give
                                those files in full with their test files and cuts;
                                --cut, --without-input and --group simulate those
                                changes together; --limit lists more than 10 per
                                part; --offset skips that many entries (default 0);
                                a test file with no closure, walk or coverage record
                                at its current inputs reads its newest stored one,
                                named as stale; without history it proposes squeal
                                warmup; /squeal:optimize audits the code behind it
"#;

fn day(ms: i64) -> String {
    squeal_zone::iso::iso_string(ms as f64)
        .unwrap_or_default()
        .chars()
        .take(10)
        .collect()
}

pub fn run(name: &str, args: &[String], io: &mut Io<'_>) -> u8 {
    if crate::own_args(args)
        .iter()
        .any(|a| a == "--help" || a == "-h")
    {
        let _ = write!(io.stdout, "{HELP}");
        return 0;
    }
    if name == "reach" && !args.iter().any(|a| a == "--json") {
        let _ = writeln!(io.stderr, "{DEPRECATED}");
    }
    let exe = std::env::current_exe().unwrap_or_default();
    let command = squeal_status::harness::status_command(io.env, &exe);
    let command = command.to_string_lossy();
    let result = Options::parse(args.iter().map(String::as_str)).and_then(|options| {
        report(&io.cwd, &options, &command).map(|answer| (options.json, answer))
    });
    let (json, answer) = match result {
        Ok(result) => result,
        Err(error) => {
            let _ = writeln!(io.stderr, "squeal impact: {error}\n\nUsage: {USAGE}");
            return 2;
        }
    };
    let unavailable = answer["available"] == Value::Bool(false);
    if json {
        let _ = writeln!(io.stdout, "{}", to_string_pretty(&answer));
    } else if unavailable {
        if let Some(message) = answer["message"].as_js_str() {
            let _ = writeln!(io.stdout, "{}", message.to_string_lossy());
        }
    } else {
        let _ = write!(io.stdout, "{}", format_report(&answer, &command, day));
    }
    u8::from(unavailable)
}

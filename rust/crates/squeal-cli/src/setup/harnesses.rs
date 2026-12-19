use super::*;
use squeal_json::object;
use std::os::unix::fs::PermissionsExt;

pub(crate) const CODEX: [&str; 2] = [
    "codex plugin marketplace add hearsay-tools/marketplace",
    "codex plugin add squeal@hearsay",
];
pub(crate) const AGY: &str = "curl -fsSL https://github.com/hearsay-tools/squeal/releases/latest/download/install.sh | sh -s -- --antigravity";
pub(crate) const DISABLED: &str = "the Squeal plugin is disabled in ~/.gemini/config/config.json (agy plugin enable squeal enables it)";
fn on_path(io: &Io<'_>, name: &str) -> Option<PathBuf> {
    std::env::split_paths(&(io.env)("PATH")?)
        .filter(|d| !d.as_os_str().is_empty())
        .map(|d| d.join(name))
        .find(|p| {
            p.metadata()
                .is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
        })
}
fn agy_cli(io: &Io<'_>) -> bool {
    [
        (io.env)("SQUEAL_ANTIGRAVITY_BIN").map(PathBuf::from),
        on_path(io, "agy"),
        on_path(io, "antigravity"),
    ]
    .into_iter()
    .flatten()
    .any(|path| {
        let probe = |args: &[&str]| listing::probe(Command::new(&path).args(args), 5, true);
        probe(&["--version"])
            .is_some_and(|v| re!(r"^\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.+-]+)?$").is_match(v.trim()))
            && probe(&["help", "plugin"]).is_some_and(|help| {
                re!(r"\buninstall\b").is_match(&help) && re!(r"\bvalidate\b").is_match(&help)
            })
    })
}
fn home(io: &Io<'_>) -> PathBuf {
    PathBuf::from((io.env)("HOME").unwrap_or_default())
}
pub(crate) fn antigravity(io: &Io<'_>) -> Value {
    let base = home(io).join(".gemini/config");
    let manifest = read_json(&base.join("plugins/squeal/plugin.json"));
    let version = s(&manifest["version"]);
    if version.is_empty() {
        return Value::Null;
    }
    let disabled = read_json(&base.join("config.json"))["plugins"]["squeal"]["enabled"]
        .as_bool()
        .map_or_else(|| yes(&manifest["disabled"]), |enabled| !enabled);
    object! {"version"=>version,"scope"=>"user","disabled"=>disabled}
}
pub(crate) fn codex(io: &Io<'_>) -> Value {
    crate::init::codex::installed(io).map_or(
        Value::Null,
        |version| object! {"version"=>version,"scope"=>"user"},
    )
}
fn claude(root: &Path, io: &Io<'_>) -> Value {
    let base =
        (io.env)("CLAUDE_CONFIG_DIR").map_or_else(|| home(io).join(".claude"), PathBuf::from);
    for entry in
        list(&read_json(&base.join("plugins/installed_plugins.json"))["plugins"]["squeal@hearsay"])
    {
        let scope = s(&entry["scope"]);
        if let Some(version) = entry["version"].as_str()
            && (scope == "user"
                || scope == "project" && Path::new(s(&entry["projectPath"])) == root)
        {
            return object! {"version"=>version,"scope"=>scope};
        }
    }
    Value::Null
}
pub(super) fn read(root: &Path, io: &Io<'_>, requested: &[String]) -> Vec<Value> {
    let mut facts = vec![
        object! {"id"=>"claude-code","onPath"=>on_path(io,"claude").is_some(),"plugin"=>claude(root,io),"installCommands"=>vec!["claude plugin marketplace add hearsay-tools/marketplace","claude plugin install squeal@hearsay"]},
        object! {"id"=>"codex","onPath"=>on_path(io,"codex").is_some(),"plugin"=>codex(io),"installCommands"=>CODEX.to_vec()},
    ];
    let on = agy_cli(io);
    let plugin = antigravity(io);
    if on || !plugin.is_null() || requested.iter().any(|s| s == "antigravity") {
        facts.push(object!{"id"=>"antigravity","onPath"=>on,"plugin"=>plugin,"installCommands"=>vec![AGY]});
    }
    facts
}

# Private hook exchange v1 (032-83)

Payloads for the private clone socket, not a new runner protocol, transport
or public entry. Only synthetic sessions on explicitly initialized scratch.
See `../squeal-daemon/src/{scratch,socket,service}/NOTES.md`. No SQL, DB
path, environment, runner results, policy, output decisions or raw event
objects in requests. Never log inputs or tokens.

## Daemon integration

Use `squeal_json::Value` for the final positional parameter and the whole
success object. Keep **two** outer request variants, not an optional pin:

- `Hook { root, registration, hook: squeal_hooks::Hook }` requires the engine
  pin even on poll, cancellation and verdict. `Hook::decode(&Value) ->
  Result<Hook, Error>`; respond with `Reply::encode(&self) -> Result<Value, Error>`.
- `HookLifecycle { root, hook: Hook<Lifecycle> }` needs no engine.
  `Hook::decode_lifecycle(&Value) -> Result<Hook<Lifecycle>, Error>`;
  respond with `LifecycleReply::encode(&self) -> Result<Value, Error>`.
  The decoder accepts only open and end, not prepare or a continuation.
  End must work without launching an engine. Open commits registration and
  owed header/primer **before** a potentially slow engine start. Return the
  consumer generation, not a claim of freshness. See `register-first` and
  `session-lifecycle` in `test/harness/`. D owns how the authorized writer
  runs when there is no daemon. Never write from a hook client.
- Reverse directions use `.encode()` on either hook and `Reply::decode(&v)`
  or `LifecycleReply::decode(&v)`. Match `Error::{Invalid,TooLarge}` to the
  corresponding refusal. Encoding uses the same checks as decoding. No
  repeated request on ambiguous outcome. Check the expected answer family
  at the call site, including after polls. `reply.matches_control(&action)`
  compares the exact ID and vote or the exact cancellation ID.

D still validates scratch, server incarnation and root, routes the variant,
checks deadlines, pins engine and consumer through waits and rechecks after
projection. Neither the codec nor registration establishes freshness. Use a
fresh view, verified keys, actual outcomes and withdrawals for current claims.

## JS examples

Each line is one inner payload as `JSON.stringify` writes it, not socket
framing. First open a resumed Pi consumer. After engine registration prepare
its start with the returned generation (collect owed text, **do not** repeat
registration). Vote only after host acceptance. A later idle wait progresses
in short calls; cancel it on input. End without starting an engine.

```jsonl
[1,"pi","s","main",["open",[42],["start","resume"]]]
{"hook":[1,"opened","g0123456789abcdef0123456789abcdef"]}
[1,"pi","s","main",["prepare","g0123456789abcdef0123456789abcdef",1000,[42],"squeal","/fixture/SKILL.md",["start","resume"]]]
{"hook":[1,"answer","g0123456789abcdef0123456789abcdef","r23456789abcdef0123456789abcdef01",["text","header\ud800"],"included"]}
[1,"pi","s","main",["verdict","r23456789abcdef0123456789abcdef01",true]]
{"hook":[1,"verdict","r23456789abcdef0123456789abcdef01",true]}
[1,"pi","s","main",["prepare","g0123456789abcdef0123456789abcdef",2000,[42],"squeal",null,["wait",3540000],"g0123456789abcdef0123456789abcdef"]]
{"hook":[1,"pending","w123456789abcdef0123456789abcdef0",250]}
[1,"pi","s","main",["poll","w123456789abcdef0123456789abcdef0"]]
{"hook":[1,"pending","w223456789abcdef0123456789abcdef0",250]}
[1,"pi","s","main",["cancel","w223456789abcdef0123456789abcdef0"]]
{"hook":[1,"cancelled","w223456789abcdef0123456789abcdef0"]}
[1,"pi","s","main",["endSession","g0123456789abcdef0123456789abcdef"]]
{"hook":[1,"ended",1]}
```

## Grammar and ownership

`[1,harness,session,agent,action]`. Exact arity. `main` for the main agent,
including Pi and every Antigravity conversation. Shell parser owns entry
selection, input guards (fork, unserved thread, noninteractive waiter),
retained roots and original event name. Shims own callback sequencing,
identity lookup, cancellation and insertion. `Harness::traits()` supplies
fixed traits from `src/harness/*/traits.ts`, never from wire input.

Lifecycle actions: `['open',process,origin]`, `['endSession',g|null]` (main,
whole session across this clone), `['endConsumer',g|null]` (OpenCode single
consumer, including main). `origin` is `['start',source|null]` (also child),
`['register']` (OpenCode), or `['inTurn',primed]` (if missing only). Preserve
an existing view for compact/reload. OpenCode `end` normalizes to one call
per target, sessions then consumers under one deadline, summing `ended` (0
or 1, requested targets processed, not removals). Do not end a whole session
on instance disposal. End and open can also miss.

Engine actions: `['prepare',g|null,startedMs,process,command,skill|null,event]`,
`['poll',w]`, `['cancel',w]`, `['verdict',r,accepted]`. A known `g` requires
that exact generation. Null lets the daemon resolve one at entry. `startedMs`
is the entry's epoch ms for Stop timing, not a new deadline. `process` is
null (unknown), `[pid]` (lookup needed), or `[pid,startTime,pidNamespace]`
(harness, not bridge). `command` is the display command; `skill` is the
retained skill path if available (never for OpenCode). No execution, install
or filesystem authority. Tool cwd is input to recognition only. Never resolve
against ambient daemon cwd.

Pi only (032-96): `Action::PrepareHanded(Box<Prepare>)` appends one `g`
**after** event. It must equal the non-null `Prepare.generation`. It means
that this instance already accepted that header. Null or absent JS `handed`
uses `Action::Prepare` with no extra field. Neither is permission to switch
generations. Keep the distinction through every deferred poll.

For `LifecycleReply::Kept(g)` only (032-137), send `Action::PrepareKept(p)`
with the **same** g and start event. Append the string `"kept"` after event,
never a second suffix. Only main Claude Code or Codex compact/reload and Pi
reload qualify. `Opened(g)` still uses plain `Prepare`. Check the live pin
and harness as usual. This distinction selects only the kept presentation
(standalone primer or silence). It never authorizes registration, renewal,
a header receipt, clearing existing debt or a change of generation. Do not
infer a keep from source, g, timestamps, or whether the header is owed.

Events (first element is the string tag; flags are booleans):

| Harness | Entries and normalization |
| --- | --- |
| All | `[before,tool,command|null,cwd]` (Pi only edit/write/bash, command only for the harness shell tool). |
| Shells | `[start,source|null]`, `[stop,active,guarded]`, `[stopSlow,guarded]`. Only Antigravity may set guarded (abort/not idle); active includes execution count. |
| claude-code, codex | `[subagentStart,source|null]`, `[prompt,interactive]`, `[subagentStop,active,fork]` (only Claude fork cleanup). Keep source until after root resolution. Pass true on Codex prompt. |
| claude-code | `[postToolBatch,edited]` reduces names with the read-only set; missing or malformed counts as edited. `[wait,timeoutMs]` for interactive main. |
| codex | `[postToolUse]`, `[interrupt]`. |
| antigravity | Start source `startup`; `[preInvocation,first]` true on zero/missing invocation. |
| pi | `[start,reason]` (startup/resume/fork/new/reload), `[run]`, `[boundary,edited,primed]`, `[settle]`. |
| opencode | `[register]`, `[prompt,true]`, `[after,tool,primer]` (request primer), `[stop,false,false]`. |
| Both shims | `[endTurn,continued]` (false on Pi), `[wait,timeoutMs]`, `[ping]`. |
| Claude main | Also `[endTurn,stopMs]`, from its Stop waiter: that Stop, in ms since boot (032-510). |

Replies are `{"hook":[1,tag,...]}`. Lifecycle: `opened,g`, `kept,g` or
`ended,count`. Only an existing main compact/reload start (Pi: reload)
can return `kept` (032-137). A new registration for the very same source
returns `opened`. Neither says whether a prior header was delivered. A
raced in-turn open conflicts rather than returning the winner's generation.
Both routes: `miss` (no answer, **not** silent Stop). Engine: `pending,w,retryMs`,
`cancelled,w`, `verdict,r,accepted` or `answer,g|null,r|null,answer`. A
non-null report ID requires a generation. Null report means no vote needed.

- Shell answers: `[silent]`, `[context,text]`, `[deny,text]`, `[block,text]`,
  `[continue,text]`, `[wake,text]` (Claude stderr and exit 2). The native
  adapter owns formatting, caps and stream completion.
- Pi: `[text,text|null]` (start/boundary/wait), `[run,primer|null,news|null]`,
  `[reason,text|null]` (before), `[report,text|null]` (settle), `[silent]`
  (endTurn/ping). Shutdown uses lifecycle end.
- OpenCode: `[register,registered,header|null,primer|null,stopWaitMs|null]`,
  `[delta,text|null,stopWaitMs|null,primer|null]` (prompt/after; omit the last
  item for absent primer), `[reason,text|null]`, `[report,text|null]` (stop),
  `[endTurn,ended]` (boolean), `[text,text|null]` (wait), `[pong]`. Null
  policy wait means absent; otherwise finite nonnegative, including fractions.

Pi only: `Reply::PiAnswer { generation, report, answer, registration }`
appends `"included"` or `"cleared"` after the answer tuple. Generation is
required. `PiRegistration::Included` requires a held report and nonempty
text or run news containing the header. Never include a handed header again.
`PiRegistration::Cleared` means the matching durable mark was observed clear,
not that a vote was sent. For no evidence use ordinary `Reply::Answer`.
Same message and report shape can accompany any of the three. Preserve all
other news and primer fields. No registration evidence on control replies.

Tokens are opaque, `g` (generation), `w` (wait) or `r` (report) plus 32
lowercase hex digits. Type and syntax are not authority. D mints fresh IDs,
binds them to server, root, engine when applicable, harness, session, agent
and generation. Waits retain original scope, budget and registration grace;
poll once per request, sleep outside socket lanes. Each Pending after Poll
must carry a fresh wait ID. Cancel only the latest ID. Cancel a wait only. Bind
reports to exact prepared effects and prior views. Commit immediate effects
separately. Ordinary EOF does nothing. Only a timely positive verdict can
clear held news. A negative verdict or expiry abandons it. Never apply a
stale or duplicate verdict to a successor. Output followed by a crash may
repeat. No lock or transaction spans host waits.

## Bounds and proof

Fixed positional shapes. Compact D9 payload caps: 192 KiB request, 1 MiB
reply including `hook`, independent of socket frame, depth and deadline
limits. Apply frame limits **before** parsing. Bound trusted producer inputs
before assembling payloads; encoding checks size, not peak memory. UTF-16
unit caps: IDs and tools 1024, source 256, command display 8192, skill and
cwd 4096, tool command 131072, pid namespace 128 (well-formed). Nonempty,
NUL-free IDs, display facts, cwd and namespace. IDs exclude LF (slot
separator). Reject rather than lossy-convert unrepresentable identities at
storage. PID 1..2147483647. Timestamps nonnegative safe integers. Wait
1..3540000 ms, retry delay 1..1000 ms, both integers. No partial events.

`tests/{exchange,answers}.rs` cover these private types, not actual delivery,
timing or shell parity. See spec 032 `research/wave-7-{shell,delivery,shims}.md`
for the observations, `src/harness/{pi,opencode}/protocol.ts` for host shapes.
No D15 change to host output claimed. Q6: daemon uses this crate and D9;
only the engine still needs the runner-host wire on that path.

## Guarded header renewal (032-107)

`Reply::Renewed { prior, generation, report, answer }` encodes exactly
`{"hook":[1,"renewed",prior,generation,report,answer]}`. Both g-tokens
are required and distinct. The r-token belongs to **generation**, not prior.
The tag asserts an included, held registration header, never a cleared mark.
Keep other news and primer fields. No extra Pi evidence field on this tag.

Only an unhanded direct `Action::Prepare` with `Some(prior)` can receive it:
Pi `Run` needs nonempty `Run.news`, Pi `Boundary` nonempty `Text`, OpenCode
interactive `Prompt` or `After` nonempty `Delta.text`. The codec checks shape;
[the socket](../squeal-daemon/src/socket/NOTES.md) checks the request match.
Not a wait or poll result. An ordinary answer still must match a supplied g.
No change to lifecycle, shell or verdict payloads, or public host behavior.

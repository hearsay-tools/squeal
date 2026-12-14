# Unbound observations (032-222)

[Tag 12](../NOTES.md#native-admission-032-149) has one additional live
operation: `["observe",H]`. Only Poll and Cancel, never a private pair or
Verdict. The success object is `{"native":["observe",route,hookSuccess]}`.
Keep the same literal settings, identity, Ready owner and original deadline.

* A registered, unguarded main Slow, Claude Wait or registered Fast (including
  a marked real child) can begin with `Admit { engine: None, prior: Expected(_) }`
  and `Route::Unbound` (`"unbound"`) Pending. No peer epoch or receipt yet.
  After a checked private Slow redirect and clean child exit, send one
  [`ResumeSlow`](../NOTES.md#native-admission-032-149) to the named Ready
  owner. The ordinary private reply still cannot carry Pending.
* At service integration, handle `Operation::Observe` **before** history
  lookup. Encode `Reply::Hook { route: route.unwrap_or(Route::Unbound), reply }`
  with `.encode(op, hook)` under the owner. None means unfinished work or
  the exact Cancelled echo. A Poll rotates the wait or returns a terminal
  History answer. Only Slow and Wait can instead bind the first Engine,
  including on Pending. An existing bound history wait cannot switch.
* `Exchange::poll` rechecks the original event and generation. Replace the
  exchange with its return value. The next control uses that engine on 9 or
  `Control { epoch }` on 12 for a history vote. Cancel consumes a pending
  exchange, Verdict a held answer. No replay on loss. The codecs check the
  immediately spent ID. The service table and bound books must reject older
  IDs, check actual priors under exclusion and arbitrate cancellation.

`tests/native_caller/observe.rs` uses a scripted Ready desk, not joined
service dispatch. The first-engine cancellation case also checks peer
rotation. `tests/socket/native/observe.rs` retains 221's bound negative.

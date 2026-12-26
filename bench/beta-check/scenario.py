"""Edits, the automatic result, its delivery and the checks on both."""
from observe import *
STARTED = int(time.time() * 1000)

suspects = {}                     # (worktree, test file) -> tests that failed beside the edited one

def measure(tag, w, mark, saved_at, readable, index):
    """Recorded, never judged: how long each batch hook took, and what the daemon was doing meanwhile."""
    runs = store('select id,started_at,ended_at,test_files from runs where worktree_id=? order by started_at', ids[w])
    activity = EV / 'activity.jsonl'; seen = []
    if activity.exists():
        seen = [x for x in map(json.loads, activity.read_text().splitlines()) if x['worktree'] == ids[w]]
    rows = []
    for (at, kind, text), (start, took) in zip(heard[w][mark:], spent[w][mark:]):
        if not kind.startswith('PostToolBatch'):
            continue
        end = start + took * 1000
        on = [(x[0].split('-')[-1], len(json.loads(x[3])), CLI_REF in x[3]) for x in runs if x[1] < end and (x[2] or end + 1) > start]
        before = [x for x in seen if x['at'] <= start][-1:]; during = [x for x in seen if start < x['at'] <= end + 500]
        moved = [k for k in ('files', 'keys', 'observed') if len({x[k] for x in before + during}) > 1]
        rows.append(dict(start=round(start), took=round(took, 3), cut=took >= LIMIT - .01, said=bool(text), told=bool(heads(text, w)[index]),
                         runs=on, cli_ref=any(x[2] for x in on), pending=(before or [{}])[0].get('pending'), unkeyed=(before or [{}])[0].get('unkeyed'), moved=moved))
    with open(EV / 'measured.jsonl', 'a') as f:
        for x in rows:
            f.write(json.dumps(dict(tag=tag, worktree=w.name, **x)) + '\n')
    told = next((x for x in rows if x['told']), None); times = sorted(x['took'] for x in rows)
    split = {name: (len(g), sum(x['cut'] for x in g)) for name, g in
             {'cli-references running': [x for x in rows if x['cli_ref']], 'another run active': [x for x in rows if x['runs'] and not x['cli_ref']],
              'no run active': [x for x in rows if not x['runs']], 'keys or inputs changed': [x for x in rows if x['moved']]}.items()}
    after = lambda x: f"{(told['start'] + told['took'] * 1000 - x) / 1000:.1f}s"
    late = f"{after(readable)} after the result was readable ({after(saved_at)} after its stamp), batch {rows.index(told) + 1}" if told and saved_at else 'not told by a batch'
    record(f'{tag} batch hooks', 'MEASURED', 0, f'told {late}; {len(rows)} batches {times[0]:.2f}/{times[len(times) // 2]:.2f}/{times[-1]:.2f}s min/median/max; '
           f'(batches, cut at {LIMIT}s) {split}; listed {sum(listing(w).values())}')

def quiet(w, limit=120):
    """Wait until no test runs in w, for 3 s: the next group starts soon after one ends."""
    t = now(); since = None
    while now() < t + limit:
        since = None if running(w) else since or now()
        if since and now() - since >= 3:
            return f'no test ran after {now() - t:.0f}s'
        sleep(.2)
    return f'STILL {running(w)} test files running after {limit}s'

class Watch:
    """Samples one worktree's store and logs each change."""
    def __init__(s, w, since, t):
        s.w, s.since, s.t, s.last, s.shown, s.listed, s.awake, s.still, s.next, s.readable = w, since, t, None, 0, None, None, now(), 0, None
    def look(s):
        x = sample(s.w, s.since); at = now() - s.t
        if x['files'] and s.listed is None:
            s.listed = at; log(s.w.name, f'+{at:.1f} listed', listing(s.w))
        if there(x['remote']) and s.awake is None:
            s.awake = at
        if x != s.last:
            s.still = now()
        if x != s.last or now() - s.shown > 30:
            log(s.w.name, f'+{at:.1f}', x); s.last, s.shown = x, now()
        return x
    def result(s, limit):
        """Wait for the result of the edited test, from a run or taken over. No manual run, no wait command."""
        while True:
            r = target(s.w, s.since)
            if r:
                s.readable = time.time() * 1000; s.look()
                log(s.w.name, f'+{now() - s.t:.1f} result {r[-1][0]} key {r[-1][1][:12]} run {r[-1][2][-8:]}')
                return r
            if now() < s.next:
                sleep(.2); continue
            x = s.look(); s.next = now() + .5
            if now() - s.t > limit:
                raise Product(f'no result of the edited test after {limit}s, last sample {x}')
            idle = x['files'] and not x['pending'] and not x['open'] and there(x['remote'])
            if idle and now() - s.still > 180:
                raise Product(f'nothing pending for 180s and no result of the edited test, last sample {x}')
    def settle(s, limit=60 if opt.store else 900, quiet=15, work=lambda: None):
        """Wait until nothing is pending or running for `quiet` seconds. A large store has hours of catch-up: there only a minute."""
        end = now() + limit; since = None
        while True:
            work(); x = s.look()
            if x['pending'] or x['open']:
                since = None
            else:
                since = since or now()
                if now() - since >= quiet:
                    return True
            if now() > end:
                log(s.w.name, 'not settled after', limit, 's'); return False
            sleep(.5)

def change(w, broken, stable):
    good, bad = edits[w.name, stable]; old, new = (good, bad) if broken else (bad, good)
    p = w / files[w]; before = p.read_text()
    if before.count(old) != 1:
        raise RuntimeError(f'{old} occurs {before.count(old)} times in {files[w]}')
    after = before.replace(old, new)
    if stable and not broken:       # new bytes, so that the stable must run it and cannot reuse a saved pass
        after = after + '// stable fix\n' if w == A else after.replace("'Fix And Review'", "'Fix and Review'")
        if after == original[w]:
            raise RuntimeError('the stable fix would have a known key')
    elif not broken and after != original[w]:
        raise RuntimeError('the fix does not restore the file')
    event(w, 'PreToolUse', old=old, new=new)
    older = running(w); since = int(time.time() * 1000); t = now(); p.write_text(after)
    log(w.name, 'EDIT', files[w], old, '=>', new)
    event(w, 'PostToolBatch', 'Edit', old=old, new=new)
    return since, t, older

def scenario(tag, w, broken, stable=False, handoff=None, limit=900, batches=1):
    """One edit: automatic result, delivery exactly once to the right session, no repeats.
    In A the next edit follows as soon as a failure is told, so older tests may still run. In B each edit waits until none does."""
    hurry = w == A and broken
    other = B if w == A else A; word = 'fail' if broken else 'pass'; mark = {x: len(heard[x]) for x in (A, B)}
    names = {k: f'{tag} {v}' for k, v in dict(edit='edit accepted', run=f'automatic run: {word}', guest='ran on the private guest',
                                              once=f'{word} reported once', other='other session silent', clean='no other failure').items()}
    with step(names['edit']) as note:
        if w == B:
            note.append(quiet(w))
        since, t, older = change(w, broken, stable)
        note.append(f'{older} test files running at the edit')
    if not passed(names['edit']):
        for k in ('run', 'guest', 'once', 'other', 'clean'):
            if k != 'guest' or not opt.local:
                skip(names[k], 'the edit did not happen')
        return None
    if handoff:
        handoff(t)
    watch = Watch(w, since, t); r = None
    with step(names['run']) as note:
        r = watch.result(limit); outcome, key, rid, at, errors = r[-1]
        note.append(f'result {(watch.readable - since) / 1000:.1f}s after the edit, stamped {(at - since) / 1000:.1f}s, listed {watch.listed and round(watch.listed, 1)}, awake {watch.awake and round(watch.awake, 1)}')
        check(outcome == word, f'result is {outcome}, expected {word}')
        if broken:
            want = [x.strip("'()").split("'")[-1] for x in edits[w.name, stable]]
            check(all(x in (errors or '') for x in want), f'the failure text does not name {want}')
        right, words = source(w, since, r[-1]); note.append(words)
        check(right, 'no completed run of this file gave the result')
    def guest():
        if opt.local:
            return
        with step(names['guest']):
            mid = lease(w)
            if broken:
                made = json.loads(meta('failed-run-remotes') or '{}').get(r[-1][2], {})
                check(any(k.endswith(files[w]) and v == mid for k, v in made.items()), 'the failing run is not recorded as run on that guest')
    def look():
        """Once, after the hook that tells the result: `status --full` can take half a minute, and the next edit in A must not wait for it."""
        guest()
        if hurry:
            return
        with step(f'{tag} status --full answers') as note:
            q = now(); text = sq(w, 'status', '--full'); q = now() - q
            note.append('names ' + str([x for x in ('awake', 'planning remote', 'remote-key', 'v' + NODE) if x in text]))
            record(f'{tag} status --full', 'MEASURED', q, f'{q:.1f}s, after {len(heard[w]) - mark[w]} hooks')
    if not r and not opt.local:
        skip(names['guest'], 'no result')
    index = 0 if broken else 1
    def told(x=w):
        return sum(heads(text, w)[index] for _, _, text in heard[x][mark[x]:])
    if not r:
        skip(names['once'], 'no result to report')
    else:
        with step(names['once']) as note:
            polls = 0; looked = False
            while polls < batches or not told() and polls < 12:       # an agent keeps working: later batches count
                event(w, 'PostToolBatch'); polls += 1
                if told() and not looked:
                    looked = True; look()
                if not told() or polls < batches:
                    sleep(3)
            if not looked:
                look()
            if not hurry:
                for _ in range(3):
                    event(w, 'PostToolBatch'); sleep(1)
            event(other, 'PostToolBatch')
            last = [now()]
            def work():                                # still untold: keep sending a batch every 5s, so the delay is measured
                if not told() and now() - last[0] > 5:
                    event(w, 'PostToolBatch'); last[0] = now()
            settled = 'not waited for' if hurry and told() else watch.settle(work=work); end = now() - t
            if not hurry:
                for _ in range(2):
                    event(w, 'PostToolBatch'); sleep(1)
                event(other, 'PostToolBatch')
            new = heard[w][mark[w]:]
            when = [(n, round(at - t, 1), kind) for n, (at, kind, text) in enumerate(new) if heads(text, w)[index]]
            wrong = sum(heads(text, w)[1 - index] for _, _, text in new)
            note.append(f'told {told()} times {when} of {len(new)} hooks, result readable at {(watch.readable - since) / 1000:.1f}s; settled {settled} at {end:.1f}s')
            check(told() == 1, f'{word} reported {told()} times'); check(not wrong, 'the opposite outcome was reported too')
            if not broken:
                check(sum(x.count('FAIL -> PASS') for _, _, x in new) == 1, 'FAIL -> PASS is not reported once')
    measure(tag, w, mark[w], r and r[-1][3], watch.readable, index)
    with step(names['other']):
        said = [text for _, _, text in heard[other][mark[other]:] if titles[w] in text or files[w] in text]
        check(not said, f'{other.name} got {len(said)} messages that name the edit in {w.name}')
    with step(names['clean']):
        bad = store("select c.test_path,c.full_name,k.outcome from known_states k join checks c on c.id=k.check_id where k.worktree_id=? and k.validity='current' and k.outcome='fail' and c.kind='test' and not (c.test_path=? and instr(c.full_name,?)>0)", ids[w], files[w], titles[w])
        for path, name, _ in bad:
            suspects.setdefault((w, path), set()).add(name)
        check(not bad, f'{len(bad)} other current failures: {bad[:8]}')
    if hurry:
        return since
    p = sq(w, 'status', '--json', files[w], expect=None)       # no wait: 3 (no answer yet) is allowed
    with step(f'{tag} status without a wait'):
        check(p.returncode in (int(broken), 3), f'exit {p.returncode}')
    log(w.name, 'status without a wait rc', p.returncode)
    log(w.name, 'transitions', store("select t.kind,t.revision from transitions t join checks c on c.id=t.check_id where t.worktree_id=? and c.test_path=? and t.at>=?", ids[w], files[w], since))
    return since

def cli_reference(tag, w):
    if opt.store:       # its old runs came with the store, and the catch-up may reach it hours later: the fresh clone covers it
        return
    with step(f'{tag} cli-references.test.ts has a saved current result') as note:
        # It lists the edited folder but does not load the file: since beta.136 it runs after the 120 s of quiet, not with the edit.
        t = now()
        while now() < t + 420 and not (selected(w).get(('server', CLI_REF)) and saved(w, 'server', CLI_REF)[0]):
            sleep(5)
        note.append(f'after {now() - t:.0f} s;')
        runs = selected(w).get(('server', CLI_REF), []); key, pending = key_of(w, 'server', CLI_REF); mine, older = saved(w, 'server', CLI_REF)
        valid = store("select k.validity,k.outcome,count(*) from known_states k join checks c on c.id=k.check_id where k.worktree_id=? and c.test_path=? group by 1,2", ids[w], CLI_REF)
        note.append(f'key {(key or "none")[:12]} pending {pending} saved {mine} older {older} states {valid} runs {runs}')
        check(runs, 'no run selected it'); check(mine, 'selected but no result saved')
        check(set(mine) <= {'pass', 'skip'} and any(v == 'current' for v, _, _ in valid), 'the saved result is not a current pass')
def no_unsaved(tag, w, since=0, required=True):
    since = max(since, STARTED if opt.store else 0)     # not the runs that came with the store
    with step(f'{tag} every file a run selected has a saved result', required):
        # The tests an edit reaches indirectly run after 120 s without an edit. Their old pass is shown as stale until then.
        # Since beta.76 results that were out of date before the edit come after the edit's own, so the wait is longer.
        # Files that such a later run selects meanwhile are not asked for: only those that had been selected at the start.
        first = {f'{p} {f} ' for p, f in selected(w, since)}
        mine = lambda: [x for x in unsaved(w, since) if any(x.startswith(f) for f in first)]
        # A first run that a second edit overtakes saves nothing, and the file has no old state to show as stale: it, too, comes after 120 s.
        t = now(); end = t + 600; bad = mine()
        while now() < end and any("'stale'" in x or 'pending None' not in x or ('states []' in x and now() < t + 300) for x in bad):
            sleep(15); bad = mine()
        log(tag, len(first), 'files, waited', round(now() - t), 's')
        check(not bad, f'{len(bad)} without a result: ' + ', '.join(x.split(' key ')[0] for x in bad))

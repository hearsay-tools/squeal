"""Makes the store of a clone as long-used as a real one: names that each test file has read or loaded, as many as
were counted in a used store (1 January 2027). plant.py <results.json.gz of the same commit> <.git/squeal of the clone>

Every daemon of the clone must be stopped. Stable and the betas keep these six rows under the same keys in the same
form. The numbers are real; which test holds which name is made up, and every name exists in the tree, while a used
store also has names that are gone."""
import contextlib, gzip, json, sqlite3, sys

MANY = (('observed.isolated', 395000), ('observedModules.isolated', 127000), ('observedDirect.isolated', 123000),
        ('observed.', 199000), ('observedModules.', 677000), ('observedDirect.', 95000))

results, state = sys.argv[1:]
files = [f for f in json.load(gzip.open(results))['testFiles'] if f['project'] == 'isolated']
every = sum(len(f['closure']['paths']) for f in files)
with contextlib.closing(sqlite3.connect(state + '/store.sqlite', timeout=20)) as db, db:
    for key, many in MANY:
        got = db.execute('select value from meta where key=?', (key,)).fetchone()
        names = json.loads(got[0]) if got else {}
        before = sum(map(len, names.values()))
        share, k = max(0, many - before) / every, 0
        for f in files:
            add = []
            for p in f['closure']['paths']:
                k += 1
                if int(k * share) != int((k - 1) * share) and p != f['path']:
                    add.append(p)
            if add:
                names[f['path']] = sorted({*names.get(f['path'], []), *add})
        db.execute('insert or replace into meta(key,value) values(?,?)', (key, json.dumps(names, separators=(',', ':'))))
        print('planted', key, before, '->', sum(map(len, names.values())), 'names')

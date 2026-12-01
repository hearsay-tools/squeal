# Throwaway probe evidence collector, run in the same dedicated sandbox.
import json
import sqlite3
import sys

connection = sqlite3.connect(sys.argv[1])
result = {
    name: json.load(open('/tmp/issue-348-' + name + '.json'))
    for name in ['before', 'after', 'old', 'why']
}
result['records'] = {
    'failures': connection.execute("select count(*) from results where outcome='fail'").fetchone()[0],
    'failedTransitions': connection.execute("select count(*) from transitions where to_outcome='fail'").fetchone()[0],
    'runs': connection.execute('select revision,test_files,end_state from runs order by started_at').fetchall(),
}
print(json.dumps(result, indent=2))

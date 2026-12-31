"""The tables of corpus.py: which cases it drives, and which differences from stable are right, with the reason."""

# A field of a case that no project or command can express: the case is left out.
CALLBACK = 'a callback of the harness, no output of a program'
MOMENT = 'a run is stopped at a moment only the harness knows'
INNER = {
    'gate': 'the slots of the gate are an option of the adapter',
    'storeGone': 'a run whose store is gone is started by a host whose daemon died',
    'removeTempDir': 'the harness removes the folder of an open instance',
    'timeoutMs': 'the time limit waits for a sign of the harness',
    'together': 'closures are asked for at one time',
    'stop': MOMENT, 'cancel': MOMENT, 'cancelBefore': MOMENT,
    'fileEndedThrows': CALLBACK, 'fileStarted': CALLBACK, 'teardown': CALLBACK,
}
# Cases left out by name.
LEFT_OUT = {
    'whose log folder goes': 'the test removes the log folder of the harness, not that of a program',
    'reports from two reporters': 'its conftest plays the reports of the plugin of stable, in which Rust has other fields',
    "a virtual module's files, there and missing": 'one test writes what the others read, so in one run none of them gets a result',
    'cannot load the coverage provider': 'the harness hands over a provider that cannot be loaded',
}
# What the program decides by itself, or what the harness asks and the store shows; the case runs without.
CHOSEN = {'lane', 'priority', 'workers', 'concurrency', 'checks', 'affected', 'unwaited', 'environment', 'globalSetups',
          'listing', 'observe'}
DRIVEN = {'files', 'runs', 'include', 'argv', 'env', 'cwd', 'inherited', 'linkedOutside', 'coverage', 'outside', 'python',
          'venv', 'project', 'edits', 'named', 'touched', 'closures', 'closuresAfter', 'thereAndBack', 'exclude',
          'excludeProjects', 'install', 'linkedInstall', 'linkedPackages', 'hostWithDeniedEnv'}

# Differences that are right as they are, or known: pattern of the case's kind and name,
# of the fact and of what Rust has there (as JSON), reason.
WANTED = [
    ('^node-test', r': environment validity adapterVersion$', r'.', 'raised in Rust, so no key is the same as in stable'),
    ('^pytest', r': environment validity (config hash|installedDependencies)$', r'^"[0-9a-f]{64}"$', 'the installed packages are in the key'),
    ('^pytest', r': environment validity nodeVersion$', r'^"native"$', 'no Node takes part in a run of pytest'),
    ('no (Python )?environment|is refused|cwd is missing', r': environment | (key|list complete|list has .*)$', r'^null$',
     'a project that cannot run is not keyed at all'),
    ('PDM', r'^answer|test_project.py .*(state|stored)$|list has .*/test_project.py$', r'^[01]$|"pass"|import file mismatch|^null$',
     'three files of one name: which of them pytest cannot import, and which it finds, depends on the files it gets in one run'),
    ('cwd is missing', r'^answer', r'^3$', 'nothing can be listed there; stable says that there is no test file'),
    ('whole run does|skips itself', r'test_skipped.py ', r'^\["skip"|^null$', 'a skipped module is one skip, not a pass with a skip'),
    ('skips itself', r'test_subtests.py test "TestGroup::test_middle"', r'^\["fail"', 'it fails in pytest; a wrong pass of stable (032-754)'),
    ('a rooted PDM include', r'build/.*test_hidden.py', r'.',
     'a broad include and one inside of a skipped folder: Rust lists what the second one names, stable does not'),
    ('a folder require is recorded', r'^answer|(state|stored)$', r'^0$|^\["pass"',
     'the test fails in stable, whose recorder loses the request (032-909)'),
    ('through a link that leads outside', r'^answer|key|(state|stored)$|list has src/', r'^3$|^true$|^"|^\[null|"stale"',
     'no result is saved of a file behind a link that leads outside; stable saves it and hears of no edit there (032-880)'),
    ('git metadata cannot be read', r'^answer: status,', r'^3$', 'stable ends with a stack trace, Rust with a sentence'),
]
WANTED += [
    ('^vitest', r': environment .*adapterVersion$', r'^"4\+observe', 'raised in Rust, so no key is the same as in stable'),
    ('^vitest.*(touched|a module only|a failing test and|an excluded|a package that is a link)', r'^answer: run$', r'^[01]$',
     'files change during the run: the wait of stable ends unfinished, Rust goes on at the new revision'),
    ('^vitest.*(touched setup|takes over an import|public folder|an env file that comes|two tsconfig targets)', r'(edits|then) .* key$',
     r'^"new"$', 'the change is an input of the test; stable does not see it there'),
    ('two tsconfig targets', r'^answer: status, then 1$|^then 1: .*part.test.ts (test "a"|list has src/part.ts)', r'^0$|^\["pass"|^null$',
     'near/part.ts is there again and the test passes; stable keeps the failure (032-718)'),
    ('extension of two parts', r'^then .*(part|back).test.ts (key|test .*)$|^answer: status, then 1$', r'^"new"$|^\["pass"|^0$',
     'the same with the longer extension (032-700)'),
    ('extension of two parts', r'^then .* list has src/(part|back|late|old)', r'^null$',
     'the longer name is there and comes before these; the walk of the imports hears of a new file (instead.rs)'),
    ('takes over an import', r'^then 0: :hub.test.ts test "reads"', r'^\["fail"', 'the new file is loaded; a wrong pass of stable (032-771)'),
    ('extension', r'^edited: .*broken.test.ts (waits$|file )', r'^null$|^\["fail"', 'stable still has it in its queue'),
    ('forgets to await', r'^answer|open.test.ts file ', r'^1$|^\["fail"', 'it fails in Vitest; a wrong pass of stable (032-590)'),
    ('a config with its own root', r'^answer: status|own.test.ts|config (attachmentsDir|coverage|root)$', r'^[01]$|"',
     'stable lists no test file there; after the edit of every file the test fails rightly (032-898)'),
    ('in one worker of three', r'^answer|"has its hook"', r'^0$|^\["pass"', 'the setup file runs for each test file as in Vitest (032-788)'),
    ('unreadable production file', r'^answer: (run|status, first)$|^first: :value.test.ts (file|test) ', r'^0$|^\["pass"',
     'its global setup writes .env again as it was; at times stable then withholds the run, Rust keeps it (032-1096)'),
    ('a configuration that sets variables', r'config env$', r'^"', 'the variables of the configuration are in it (032-1096)'),
]
WANTED += [
    ('^jest', r': environment \w+ config recorder$', r'^"[0-9a-f]{64}"$', 'the recorder is raised in Rust, so no key is the same as in stable'),
]
# Cases in which neither program stores a result.
NO_RESULT = {
    'runs in the test process': 'node --test gives no report for a file with --test-isolation=none; both say so and exit 3',
    'git metadata cannot be read': 'neither program starts there',
    'through a link that leads outside': 'Rust saves none, see above',
    'under --test-isolation=none': 'the same',
    'whose global setup throws': 'no test runs',
    'whose cwd is missing': 'it has no test file',
    'runs nothing': 'both refuse the project',
    'no Python environment': 'both refuse the project',
    'is refused': 'both refuse the project',
}

# Jest cases of jest_cases.py whose answer is wrong and known: part of the name, steps, row or reason.
SAME = ('the edit', 'edited while stopped')
JEST = [
    ('a new file in moduleDirectories', SAME, '032-766: the walk of the imports does not know this setting; stable too'),
    ('a computed require that is there later', SAME, '032-1075: the name is not known before; stable too'),
    ('a variable of the shell', SAME, '032-1291: the variable is not in the key; stable too'),
    ('what the global setup imports', SAME, 'only the file of the global setup is in the key; stable too'),
    ('a mock of a package that appears', SAME, 'a new file in __mocks__ beside node_modules is not looked for; stable too'),
]

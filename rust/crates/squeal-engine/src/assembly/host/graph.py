# squeal-graph: run under the selected interpreter with -I -S. Parse source
# only. Never import project code to find a module or run .pth instructions.
import ast, functools, json, os, shlex, stat, sys
from pathlib import Path

with open(sys.argv[1], encoding='utf8') as stream:
    request = json.load(stream)
root = Path.cwd()
cwd = root / request['cwd']
top = root / request['rootdir']
variants = request['variants']
# --confcutdir bounds conftests, not the package chain. A nested pytest
# rootdir with __init__.py can put its parent on sys.path.
locations = {cwd}
plugins = set(request['plugins'])
mapped = request['mapped']
image = None
if request['image']:
    image, extra, installed, mapped, env = probe(request['overlay'], request['config'])
    request['paths'].extend(extra)
    plugins.update(installed)
    variants = [env]


def inside(path):
    return (path == root or root in path.parents) and not any(
        name == '.venv' for name in path.relative_to(root).parts)


def location(base, entry):
    path = Path(os.path.abspath(base / entry))
    if inside(path):
        locations.add(path)


for parent in top.parents:
    if inside(parent):
        locations.add(parent)
for entry in request['paths']:
    location(top, entry)
for env in variants:
    for entry in env.get('PYTHONPATH', '').split(os.pathsep):
        location(cwd, entry)
    for entry in env.get('PYTEST_PLUGINS', '').split(','):
        if entry.strip():
            plugins.add(entry.strip())
    opts = iter(request['args'] + shlex.split(env.get('PYTEST_ADDOPTS', '')))
    for option in opts:
        if option.startswith('-p'):
            name = option[2:] or next(opts)
            if not name.startswith('no:'):
                plugins.add(name)
        if option in ('-o', '--override-ini') or option.startswith(('-o', '--override-ini=')):
            setting = next(opts) if option in ('-o', '--override-ini') else option.split('=', 1)[1] if option.startswith('--') else option[2:]
            if setting.startswith('pythonpath='):
                for entry in shlex.split(setting.split('=', 1)[1]):
                    location(top, entry)


def seeds(file):
    path = root / file
    yield path
    for directory in path.parents:
        if not inside(directory):
            raise ValueError('test outside pytest rootdir')
        locations.add(directory)
        yield directory / '__init__.py'
        yield directory / 'conftest.py'
        if directory == top:
            break


# Consider every possible pytest batch basedir, not just this file's. Keep
# both package and module candidates even when the current winner is external.
starts = [list(seeds(file)) for file in request['files']]


def candidates(name, bases=None):
    parts = name.split('.') if name else []
    if not all(p.isidentifier() for p in parts):
        raise ValueError('unsupported import ' + name)
    pending = locations if bases is None else bases
    for i, part in enumerate(parts):
        pending = {base / part for base in pending}
        if i == 0 and bases is None:
            for module, target in mapped:
                if module == part and inside(Path(target)):
                    path = Path(target)
                    if path.suffix == '.py':
                        yield path
                        if path.name == '__init__.py':
                            pending.add(path.parent)
                    else:
                        pending.add(path)
        for path in pending:
            yield path.with_suffix('.py')
            yield path / '__init__.py'


def call_import(path, node, issues):
    fn = getattr(node.func, 'id', getattr(node.func, 'attr', None))
    if fn in ('__import__', 'import_module'):
        arg = node.args[0] if node.args else next(
            (kw.value for kw in node.keywords if kw.arg == 'name'), None)
        if (isinstance(arg, ast.Constant) and isinstance(arg.value, str)
                and all(part.isidentifier() for part in arg.value.split('.'))):
            yield from candidates(arg.value)
        else:
            issues.add(f'{path.relative_to(root)}:{node.lineno}: dynamic {fn}')


def imports(path, node, issues):
    if isinstance(node, ast.Import):
        for alias in node.names:
            yield from candidates(alias.name)
    elif isinstance(node, ast.ImportFrom):
        bases = None if not node.level else [path.parents[node.level - 1]]
        module = node.module or ''
        yield from candidates(module, bases)
        for alias in node.names:
            if alias.name != '*':
                yield from candidates((module + '.' if module else '') + alias.name, bases)
    elif isinstance(node, ast.Call):
        yield from call_import(path, node, issues)
    elif isinstance(node, (ast.Assign, ast.AnnAssign)):
        targets = node.targets if isinstance(node, ast.Assign) else [node.target]
        if any(isinstance(t, ast.Name) and t.id == 'pytest_plugins' for t in targets):
            names = ast.literal_eval(node.value)
            for name in names.split(',') if isinstance(names, str) else names:
                yield from candidates(name)


@functools.lru_cache(None)
def edges(path):
    if inside(path) and path.parent.resolve() != path.parent:
        # Behind a link. The key tells that from the name, for the tests that
        # import it alone; one inside is followed too, so a new file is seen.
        target = path.resolve()
        return ((target,) if inside(target) else ()), ()
    if not inside(path) or path.resolve() != path:
        raise ValueError('unproven pytest path: ' + str(path))
    try:
        mode = path.stat().st_mode
    except (FileNotFoundError, NotADirectoryError):
        return (), ()
    if not stat.S_ISREG(mode):
        raise ValueError('not regular: ' + str(path))
    dependencies, issues = set(), set()
    try:
        tree = ast.parse(path.read_bytes(), str(path))
    except SyntaxError as error:
        # Keep the broken file and its package chain. Pytest owns the
        # collection error; only closures reaching this file are incomplete.
        issues.add(f'{path.relative_to(root)}:{error.lineno or 1}: does not parse')
    else:
        for node in ast.walk(tree):
            dependencies.update(imports(path, node, issues))
    for parent in path.parents:
        if not inside(parent):
            break
        dependencies.add(parent / '__init__.py')
    return dependencies, issues


def closure(todo):
    visited, issues = set(), set()
    while todo:
        path = todo.pop()
        if path not in visited:
            visited.add(path)
            dependencies, unresolved = edges(path)
            todo.extend(dependencies)
            issues.update(unresolved)
    return sorted(str(path.relative_to(root)) for path in visited), sorted(issues)


shared, issues = closure([p for name in plugins for p in candidates(name)])
files = []
for start in starts:
    paths, own = closure(start)
    files.append(dict(paths=paths, incomplete=own + issues))
print(json.dumps(dict(image=image, files=files, plugins=shared)))

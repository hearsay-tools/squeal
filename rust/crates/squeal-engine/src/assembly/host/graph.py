# squeal-graph: run under the selected interpreter with -I -S. Parse source
# only. Never import project code to find a module or run .pth instructions.
import ast, json, os, shlex, stat, sys
from pathlib import Path

with open(sys.argv[1], encoding='utf8') as stream:
    request = json.load(stream)
root = Path.cwd()
cwd = root / request['cwd']
top = root / request['rootdir']
variants = request['variants']
# --confcutdir bounds conftests, not the package chain. A nested pytest
# rootdir with __init__.py can put its parent on sys.path.
plugins = set(request['plugins'])
mapped = request['mapped']
image = None
if request['image']:
    image, extra, installed, mapped, env = probe(request['overlay'], request['config'])
    request['paths'].extend(extra)
    plugins.update(installed)
    variants = [env]


# Paths are plain text below. With `Path`, the objects for the names that are not
# there took most of a listing (032-981).
TOP = str(root)
UNDER = TOP.rstrip('/') + '/'


def inside(path):
    return path == TOP or path.startswith(UNDER) and '.venv' not in path[len(UNDER):].split('/')


def relative(path):
    return path[len(UNDER):]


def under(directory, name):
    return directory + name if directory == '/' else directory + '/' + name


def parents(path):
    while path != '/':
        path = path.rpartition('/')[0] or '/'
        yield path


def location(base, entry):
    path = os.path.abspath(base / entry)
    if inside(path):
        locations.add(path)


locations = {str(cwd)}
for parent in parents(str(top)):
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
    path = str(root / file)
    found = [path]
    for directory in parents(path):
        if not inside(directory):
            raise ValueError('test outside pytest rootdir')
        locations.add(directory)
        found += [under(directory, '__init__.py'), under(directory, 'conftest.py')]
        if directory == str(top):
            break
    return found


# Consider every possible pytest batch basedir, not just this file's. Keep
# both package and module candidates even when the current winner is external.
starts = [seeds(file) for file in request['files']]


def mapping(part, pending):
    for module, target in mapped:
        path = Path(target)
        if module == part and inside(str(path)):
            if path.suffix == '.py':
                yield str(path)
                if path.name == '__init__.py':
                    pending.add(str(path.parent))
            else:
                pending.add(str(path))


def candidates(name, bases=None):
    parts = name.split('.') if name else []
    if not all(p.isidentifier() for p in parts):
        raise ValueError('unsupported import ' + name)
    found, pending = [], locations if bases is None else bases
    for i, part in enumerate(parts):
        pending = {under(base, part) for base in pending}
        if i == 0 and bases is None and mapped:
            found += mapping(part, pending)
            found += [str(Path(path).with_suffix('.py')) for path in pending]
        else:
            found += [path + '.py' for path in pending]
        found += [path + '/__init__.py' for path in pending]
    return found


known = {}


def anywhere(name):
    # What a name can be depends on the place only for a relative import.
    if name not in known:
        known[name] = candidates(name)
    return known[name]


def call_import(path, node, issues):
    fn = getattr(node.func, 'id', getattr(node.func, 'attr', None))
    if fn in ('__import__', 'import_module'):
        arg = node.args[0] if node.args else next(
            (kw.value for kw in node.keywords if kw.arg == 'name'), None)
        if (isinstance(arg, ast.Constant) and isinstance(arg.value, str)
                and all(part.isidentifier() for part in arg.value.split('.'))):
            return anywhere(arg.value)
        issues.add(f'{relative(path)}:{node.lineno}: dynamic {fn}')
    return ()


computed_plugins = set()


def plugin_imports(path, node, issues):
    # Never evaluate a declaration. Pytest registers the computed names and
    # the runtime reporter records their imports for the reaching tests.
    value = node.value
    if isinstance(value, (ast.List, ast.Tuple)):
        names = [item.value if isinstance(item, ast.Constant) else None for item in value.elts]
    elif isinstance(value, ast.Constant) and isinstance(value.value, str):
        names = value.value.split(',')
    else:
        names = [None]
    for name in names:
        if isinstance(name, str) and all(part.isidentifier() for part in name.split('.')):
            yield from anywhere(name)
        else:
            computed_plugins.add(path)
            issues.add(f'{relative(path)}:{node.lineno}: computed pytest_plugins')


def imports(path, node, issues):
    if isinstance(node, ast.Import):
        for alias in node.names:
            yield from anywhere(alias.name)
    elif isinstance(node, ast.ImportFrom):
        module = node.module or ''
        names = [(module + '.' if module else '') + alias.name
                 for alias in node.names if alias.name != '*']
        bases = [list(parents(path))[node.level - 1]] if node.level else None
        for name in [module, *names]:
            yield from candidates(name, bases) if bases else anywhere(name)
    elif isinstance(node, ast.Call):
        yield from call_import(path, node, issues)
    elif isinstance(node, (ast.Assign, ast.AnnAssign)):
        targets = node.targets if isinstance(node, ast.Assign) else [node.target]
        if any(isinstance(t, ast.Name) and t.id == 'pytest_plugins' for t in targets):
            yield from plugin_imports(path, node, issues)


def statements(tree):
    # Only a statement can hold another one, and a file without these words has
    # nothing else to look for.
    todo = [tree]
    while todo:
        node = todo.pop()
        yield node
        for field in ('body', 'handlers', 'orelse', 'finalbody', 'cases'):
            todo += getattr(node, field, ())


def nodes(source, tree):
    plain = source.isascii() and not any(
        word in source for word in (b'__import__', b'import_module', b'pytest_plugins'))
    return statements(tree) if plain else ast.walk(tree)


# Of each folder on the way: whether a link leads there, and its __init__.py
# with those above it.
places = {}


def folder(directory):
    if directory not in places:
        chain = [under(directory, '__init__.py')]
        for parent in parents(directory):
            if not inside(parent):
                break
            chain.append(under(parent, '__init__.py'))
        places[directory] = os.path.realpath(directory) != directory, chain
    return places[directory]


def read(path):
    if not inside(path):
        raise ValueError('unproven pytest path: ' + path)
    linked, chain = folder(os.path.dirname(path)) if path != TOP else (False, [])
    if linked:
        # Behind a link. The key tells that from the name, for the tests that
        # import it alone; one inside is followed too, so a new file is seen.
        target = os.path.realpath(path)
        return ((target,) if inside(target) else ()), ()
    try:
        mode = os.lstat(path).st_mode
    except (FileNotFoundError, NotADirectoryError):
        return (), ()
    if stat.S_ISLNK(mode):
        raise ValueError('unproven pytest path: ' + path)
    if not stat.S_ISREG(mode):
        raise ValueError('not regular: ' + path)
    dependencies, issues = set(chain), set()
    with open(path, 'rb') as stream:
        source = stream.read()
    try:
        tree = ast.parse(source, path)
    except SyntaxError as error:
        # Keep the broken file and its package chain. Pytest owns the
        # collection error; only closures reaching this file are incomplete.
        issues.add(f'{relative(path)}:{error.lineno or 1}: does not parse')
    else:
        for node in nodes(source, tree):
            dependencies.update(imports(path, node, issues))
    return dependencies, issues


edges = {}


def closure(todo):
    visited, issues = set(todo), set()
    todo = list(visited)
    while todo:
        path = todo.pop()
        if path not in edges:
            edges[path] = read(path)
        dependencies, unresolved = edges[path]
        for new in dependencies:
            if new not in visited:
                visited.add(new)
                todo.append(new)
        issues.update(unresolved)
    return sorted(map(relative, visited)), sorted(issues)


shared, issues = closure([p for name in plugins for p in candidates(name)])
files = []
for start in starts:
    paths, own = closure(start)
    files.append(dict(paths=paths, incomplete=own + issues))
print(json.dumps(dict(image=image, files=files, plugins=shared, computed=bool(computed_plugins))))

# Shared by discovery and the payload bootstrap. -I -S keeps .pth and project
# code out of discovery. Fingerprint content, not inode, clock or Docker ID.
import ast, hashlib, json, os, re, site, sys, sysconfig, urllib.parse
from pathlib import Path

# The digest holds each text as it is. Up to beta.81 it held them with one kind
# of line end, and an empty pyvenv.cfg as a missing one. A result stored under
# such a digest does not say which of the two it is of: change the mark then.
MARK = 'squeal-pytest-2\n'

VARIABLES = ('PYTHONPATH', 'PYTHONSAFEPATH', 'PYTHONNOUSERSITE', 'PYTEST_ADDOPTS',
             'PYTEST_PLUGINS', 'PYTEST_DISABLE_PLUGIN_AUTOLOAD', 'PY_IGNORE_IMPORTMISMATCH')


def strings(nodes):
    values = [getattr(node, 'value', None) for node in nodes]
    return values if len(values) == 2 and all(isinstance(v, str) for v in values) else None


def editable(source, mapped):
    # Pairs of plain strings only. A hook can compute the rest, or be broken:
    # its text is in the digest, and Python goes on without it.
    try:
        tree = ast.parse(raw(source))
    except (SyntaxError, ValueError):
        return
    for node in ast.walk(tree):
        if isinstance(node, (ast.Assign, ast.AnnAssign)) and isinstance(node.value, ast.Dict):
            targets = node.targets if isinstance(node, ast.Assign) else [node.target]
            if any(getattr(t, 'id', '') == 'MAPPING' for t in targets):
                pairs = zip(node.value.keys, node.value.values)
                mapped.extend(filter(None, map(strings, pairs)))
        if isinstance(node, ast.Call) and getattr(node.func, 'attr', '') == 'map_module':
            mapped.extend(filter(None, [strings(node.args)]))


def decoded(data):
    # One text for each content, also for bytes that are not UTF-8.
    return data.decode('utf-8', 'surrogateescape')


def raw(text):
    return text.encode('utf-8', 'surrogateescape')


class Mount:
    # Record the same bytes and names used by this probe, including absent
    # candidates. Never ask the daemon to read an image path on the host.
    def __init__(self):
        self.root = Path.cwd()
        self.inputs = []

    def record(self, kind, path, value):
        if self.root in path.parents:
            self.inputs.append([kind, str(path.relative_to(self.root)), value])

    def interpreter(self, path):
        for _ in range(40):
            if self.root not in path.parents:
                return
            if not path.is_symlink():
                self.read(path)
                return
            target = os.readlink(path)
            self.record('link', path, target)
            path = Path(os.path.abspath(path.parent / target))
        raise ValueError('unresolved mounted interpreter')

    def read(self, path):
        data = path.read_bytes() if path.is_file() else None
        self.record('file', path, hashlib.sha256(data).hexdigest() if data is not None else None)
        return data

    def text(self, path):
        data = self.read(path)
        return decoded(data) if data is not None else None

    def listing(self, base):
        names = None
        if base.is_dir():
            names = sorted(n for n in os.listdir(base) if n != '__pycache__')
        self.record('dir', base, names)
        return names

    def optional(self, base):
        # False where this user cannot read it: Python then imports nothing from
        # it. No input can say so: the daemon could not read it either.
        try:
            os.stat(base)  # From Python 3.14 on, is_dir hides a closed parent.
            return self.listing(base)
        except PermissionError:
            return False
        except OSError:
            return self.listing(base)


def sites(prefix, data, env):
    # As site.venv() decides it: a pyvenv.cfg makes a venv, also an empty one,
    # and without the setting the packages of the system stay in reach.
    system, dirs = True, []
    if data is not None:
        for line in data.splitlines():
            key, equals, value = line.partition('=')
            if equals and key.strip().lower() == 'include-system-site-packages':
                system = value.strip().lower() == 'true'
        # Under -S, Python before 3.14 still has the base prefix. On Debian
        # site.getsitepackages would also substitute dist-packages here.
        scheme = 'venv' if 'venv' in sysconfig.get_scheme_names() else 'posix_prefix'
        roots = dict(base=str(prefix), platbase=str(prefix))
        dirs.extend(sysconfig.get_path(k, scheme, vars=roots) for k in ('purelib', 'platlib'))
    if system:
        if not env.get('PYTHONNOUSERSITE'):
            dirs.append(site.getusersitepackages())
        dirs.extend(site.getsitepackages())
        # From 3.14 on, those are of the venv.
        dirs.extend(site.getsitepackages([sys.base_prefix, sys.base_exec_prefix]))
    return dirs


def inputs(base, name, entries, paths, mapped, mount):
    if name.endswith('.pth') and not name.startswith('.'):
        text = mount.text(base / name)
        entries.append([name, text])
        # A link to nothing has no text.
        for line in (text or '').splitlines():
            if line.startswith(('import ', 'import\t')):
                module = re.match(r'import[ \t]+([A-Za-z_]\w*)', line, re.ASCII)
                code = mount.text(base / (module[1] + '.py')) if module else None
                if code is not None:
                    entries.append([module[1], code])
                    editable(code, mapped)
            elif line and not line.startswith('#'):
                paths.append(str(base / line.rstrip()))


def plugin_modules(text):
    # As importlib.metadata reads it: names differ in case, and one can repeat.
    active = False
    for line in map(str.strip, text.splitlines()):
        if line.startswith('['):
            active = line == '[pytest11]'
        elif active and '=' in line and not line.startswith(('#', ';')):
            yield line.partition('=')[2].split(':')[0].strip()


def distribution(base, name, entries, plugins, mount, own):
    if name.endswith('.dist-info'):
        for file in ('direct_url.json', 'entry_points.txt'):
            text = mount.text(base / name / file)
            if text is not None:
                entries.append([name, file, text])
                if file == 'entry_points.txt':
                    plugins.extend(filter(None, plugin_modules(text)))
                elif own:
                    refuse_outside(base, name, text)


def code_free(directory):
    seen = 0
    for parent, dirs, files in os.walk(directory, onerror=refuse):
        seen += len(dirs) + len(files)
        paths = [os.path.join(parent, n) for n in dirs + files]
        if seen > 10_000 or any(map(os.path.islink, paths)) or any(
                n.endswith(('.py', '.pyc', '.pyd', '.so')) or not os.path.isfile(os.path.join(parent, n))
                for n in files):
            return False
        dirs[:] = [n for n in dirs if n not in ('.venv', '__pypackages__')]
    return True


def refuse(error):
    raise error


def adds_no_code(base, line):
    if not line or line.startswith('#'):
        return True
    if not line.startswith(('import ', 'import\t')):
        path = base / line
        return path.is_dir() and not path.is_symlink() and code_free(path)
    finder = re.fullmatch(r'import (__editable___\w+_finder); \1\.install\(\)', line, re.ASCII)
    code = decoded((base / (finder[1] + '.py')).read_bytes()) if finder else ''
    return all(re.search(rf'^{k}(?:\s*:[^=\n]*)?\s*=\s*\{{\}}\s*$', code, re.M)
               for k in ('MAPPING', 'NAMESPACES'))


def build_stage(base, name, directory):
    # Spec 027 D3: what a build stage leaves of an editable install has no code.
    try:
        if directory.is_symlink() or not directory.is_dir() or any(
                os.path.lexists(p / '.git') for p in (directory, *directory.parents)):
            return False
        record = decoded((base / name / 'RECORD').read_bytes())
        files = [line.split(',')[0].strip('"') for line in record.splitlines()]
        return code_free(directory) and all(
            adds_no_code(base, line.rstrip())
            for f in files if f.endswith('.pth') and '/' not in f and '\\' not in f
            for line in decoded((base / f).read_bytes()).splitlines())
    except OSError:
        return False


def file_path(url):
    # As Node's fileURLToPath reads it, for stable's answer. None: it rejects it.
    # Node can fold a host outside ASCII to localhost, so such a host counts.
    url = re.sub('[\t\n\r]', '', url[5:].rstrip(''.join(map(chr, range(33)))))
    url = re.split('[?#]', url)[0].replace('\\', '/')
    url = re.sub('^/*([A-Za-z])[:|](?=/|$)', r'/\1:', url)
    host, _, path = url[2:].partition('/') if url.startswith('//') else ('', '', url)
    host = urllib.parse.unquote(host).lower()
    if host.isascii() and host not in ('', 'localhost'):
        return None
    path = os.path.normpath('/' + re.sub('%2[Ee]', '.', path).lstrip('/'))
    if re.search('%(2[Ff]|(?![0-9A-Fa-f]{2}))', path):
        return None
    return urllib.parse.unquote(path, errors='strict')


def refuse_outside(base, name, text):
    # No key holds code outside the worktree. Pytest here refuses it as well.
    try:
        source = json.loads(text)
        if source['dir_info']['editable'] is not True or not source['url'].startswith('file:'):
            return
        path = file_path(source['url'])
    except (ValueError, KeyError, TypeError, AttributeError):
        return
    if path is None:
        return
    root, directory = Path(os.path.realpath(os.getcwd())), Path(os.path.realpath(path))
    if root not in (directory, *directory.parents) and not build_stage(base, name, directory):
        # Without a traceback, which would leave no room for the reason.
        sys.exit(f'{name} editable outside worktree: {directory}. Install it from this worktree.')


def pytest_version(names):
    found = (n[7:-10] for n in names if n.startswith('pytest-') and n.endswith('.dist-info'))
    return next(found, 'unknown')


def stable_folder(lib, names, data):
    # The one folder of packages that stable reads, also where Python uses
    # another: of the version that pyvenv.cfg names, else the only one there is.
    pairs = {}
    for line in re.split('\r?\n', data or ''):
        key, equals, value = line.partition('=')
        if key and equals:
            pairs[key.strip().lower()] = value.strip()
    version = re.match(r'[0-9]+\.[0-9]+', pairs.get('version_info', pairs.get('version', '')))
    named = 'python' + version[0] if version else None
    places = [lib / n / 'site-packages' for n in ([named] if named in names else names)]
    found = [f for f in places if os.path.lexists(f)]
    return [str(found[0])] if len(found) == 1 else []


def folders(executable, env, mount):
    # One set for all uses. Code outside the worktree is refused in those of the
    # interpreter's own prefix. Of any other folder beside it only the names
    # count: a .pth file can put it on the path.
    prefix = executable.parent.parent
    data = mount.text(prefix / 'pyvenv.cfg')
    lib = prefix / 'lib'
    names = mount.listing(lib) or []
    dirs = [*sites(prefix, data, env), *stable_folder(lib, names, data)]
    others = [lib / n / 'site-packages' for n in names]
    others = [[str(d), mount.optional(d)] for d in others if str(d) not in dirs]
    own = [d for d in dirs if prefix in Path(d).parents]
    return data, dirs, own, [o for o in others if o[1] is not None]


def probe(overlay, config):
    variables = {**os.environ, **overlay}
    env = {k: variables[k] for k in VARIABLES if k in variables}
    executable = Path(sys.executable)
    mount = Mount()
    mount.interpreter(executable)
    data, dirs, own, others = folders(executable, env, mount)
    entries, paths, plugins, mapped = [*others], [], [], []
    version = None
    for directory in dict.fromkeys(dirs):
        base = Path(directory)
        names = mount.listing(base)
        if names is None:
            continue
        entries.append([directory, names])
        marker = mount.read(base / 'pytest/__init__.py')
        if version is None and marker is not None:
            version = pytest_version(names)
            entries.append(hashlib.sha256(marker).hexdigest())
        for name in names:
            inputs(base, name, entries, paths, mapped, mount)
            distribution(base, name, entries, plugins, mount, directory in own)
    closed = [folder for folder, names in others if names is False]
    paths = [p for p in paths if os.path.abspath(p) not in closed]
    if not version:
        raise ValueError('no installed pytest in image')
    settings = decoded(Path(config).read_bytes()) if config else None
    evidence = [str(executable.resolve()), sys.version, sys.implementation.name,
                sys.implementation.cache_tag, data, entries, env, config, settings]
    here = os.getcwd() + '/'
    portable = json.dumps(evidence, sort_keys=True).replace(here, '<worktree>/')
    # A path of the worktree in pyvenv.cfg (`python -m venv` writes one), in the
    # configuration or in a variable is not replaced in stable's key. It tells two
    # worktrees apart, and with them differences that no key holds.
    named = [v for v in (data, settings, *env.values()) if v and here in v]
    if named:
        portable += json.dumps(named)
    digest = hashlib.sha256((MARK + portable).encode()).hexdigest()
    return [version, digest, mount.inputs], paths, plugins, mapped, env

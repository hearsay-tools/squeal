# Shared by discovery and the payload bootstrap. -I -S keeps .pth and project
# code out of discovery. Fingerprint content, not inode, clock or Docker ID.
import ast, configparser, hashlib, json, os, site, sys, sysconfig
from pathlib import Path


VARIABLES = ('PYTHONPATH', 'PYTHONSAFEPATH', 'PYTHONNOUSERSITE', 'PYTEST_ADDOPTS',
             'PYTEST_PLUGINS', 'PYTEST_DISABLE_PLUGIN_AUTOLOAD', 'PY_IGNORE_IMPORTMISMATCH')


def editable(source, mapped):
    for node in ast.walk(ast.parse(source)):
        if isinstance(node, (ast.Assign, ast.AnnAssign)):
            targets = node.targets if isinstance(node, ast.Assign) else [node.target]
            if any(getattr(t, 'id', '') == 'MAPPING' for t in targets):
                mapped.extend(ast.literal_eval(node.value).items())
        if isinstance(node, ast.Call) and getattr(node.func, 'attr', '') == 'map_module':
            mapped.append([ast.literal_eval(arg) for arg in node.args])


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
        return data.decode().replace('\r\n', '\n').replace('\r', '\n') if data is not None else None

    def listing(self, base):
        names = None
        if base.is_dir():
            names = sorted(n for n in os.listdir(base) if n != '__pycache__')
        self.record('dir', base, names)
        return names


def sites(executable, env, mount):
    prefix = executable.parent.parent
    cfg = prefix / 'pyvenv.cfg'
    data = mount.text(cfg) or ''
    system = not data or any(line.replace(' ', '').lower() == 'include-system-site-packages=true'
                             for line in data.splitlines())
    dirs = []
    if data:
        # Under -S, Python before 3.14 still has the base prefix. On Debian
        # site.getsitepackages would also substitute dist-packages here.
        scheme = 'venv' if 'venv' in sysconfig.get_scheme_names() else 'posix_prefix'
        roots = dict(base=str(prefix), platbase=str(prefix))
        dirs.extend(sysconfig.get_path(k, scheme, vars=roots) for k in ('purelib', 'platlib'))
    if system:
        if not env.get('PYTHONNOUSERSITE'):
            dirs.append(site.getusersitepackages())
        dirs.extend(site.getsitepackages())
    return data, dirs


def inputs(base, name, entries, paths, mapped, mount):
    if name.endswith('.pth') and not name.startswith('.'):
        text = mount.text(base / name)
        entries.append([name, text])
        for line in text.splitlines():
            if line.startswith(('import ', 'import\t')):
                module = line.split()[1].split(';')[0]
                source = base / (module + '.py')
                code = mount.text(source) if module.isidentifier() else None
                if code is not None:
                    entries.append([module, code])
                    editable(code, mapped)
            elif line and not line.startswith('#'):
                paths.append(str(base / line.rstrip()))


def distribution(base, name, entries, plugins, mount):
    if name.endswith('.dist-info'):
        for file in ('direct_url.json', 'entry_points.txt'):
            path = base / name / file
            text = mount.text(path)
            if text is not None:
                entries.append([name, file, text])
                if file == 'entry_points.txt':
                    parser = configparser.ConfigParser(interpolation=None, strict=False)
                    parser.read_string(text)
                    if 'pytest11' in parser:
                        plugins.extend(v.split(':')[0].strip() for v in parser['pytest11'].values() if v)


def probe(overlay, config):
    variables = {**os.environ, **overlay}
    env = {k: variables[k] for k in VARIABLES if k in variables}
    executable = Path(sys.executable)
    mount = Mount()
    mount.interpreter(executable)
    data, dirs = sites(executable, env, mount)
    entries, paths, plugins, mapped = [], [], [], []
    version = None
    for directory in dict.fromkeys(dirs):
        base = Path(directory)
        names = mount.listing(base)
        if names is None:
            continue
        entries.append([directory, names])
        marker = mount.read(base / 'pytest/__init__.py')
        if version is None and marker is not None:
            version = next((n[7:-10] for n in names if n.startswith('pytest-')
                            and n.endswith('.dist-info')), 'unknown')
            entries.append(hashlib.sha256(marker).hexdigest())
        for name in names:
            inputs(base, name, entries, paths, mapped, mount)
            distribution(base, name, entries, plugins, mount)
    if not version:
        raise ValueError('no installed pytest in image')
    evidence = [str(executable.resolve()), sys.version, sys.implementation.name,
                sys.implementation.cache_tag, data, entries, env, config,
                Path(config).read_text() if config else None]
    here = os.getcwd() + '/'
    portable = json.dumps(evidence, sort_keys=True).replace(here, '<worktree>/')
    # A path of the worktree in pyvenv.cfg (`python -m venv` writes one) or in a
    # variable is not replaced in stable's key. It tells two worktrees apart, and
    # with them differences that no key holds. Without one the digest is as before.
    named = [v for v in (data, *env.values()) if here in v]
    if named:
        portable += json.dumps(named)
    digest = hashlib.sha256(portable.encode()).hexdigest()
    return [version, digest, mount.inputs], paths, plugins, mapped, env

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


def sites(executable, env):
    prefix = executable.parent.parent
    cfg = prefix / 'pyvenv.cfg'
    data = cfg.read_text() if cfg.is_file() else ''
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


def inputs(base, name, entries, paths, mapped):
    if name.endswith('.pth') and not name.startswith('.'):
        text = (base / name).read_text()
        entries.append([name, text])
        for line in text.splitlines():
            if line.startswith(('import ', 'import\t')):
                module = line.split()[1].split(';')[0]
                source = base / (module + '.py')
                if module.isidentifier() and source.is_file():
                    code = source.read_text()
                    entries.append([module, code])
                    editable(code, mapped)
            elif line and not line.startswith('#'):
                paths.append(str(base / line.rstrip()))


def distribution(base, name, entries, plugins):
    if name.endswith('.dist-info'):
        for file in ('direct_url.json', 'entry_points.txt'):
            path = base / name / file
            if path.is_file():
                text = path.read_text()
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
    data, dirs = sites(executable, env)
    entries, paths, plugins, mapped = [], [], [], []
    version = None
    for directory in dict.fromkeys(dirs):
        base = Path(directory)
        if not base.is_dir():
            continue
        names = sorted(n for n in os.listdir(base) if n != '__pycache__')
        entries.append([directory, names])
        marker = base / 'pytest/__init__.py'
        if version is None and marker.is_file():
            version = next((n[7:-10] for n in names if n.startswith('pytest-')
                            and n.endswith('.dist-info')), 'unknown')
            entries.append(hashlib.sha256(marker.read_bytes()).hexdigest())
        for name in names:
            inputs(base, name, entries, paths, mapped)
            distribution(base, name, entries, plugins)
    if not version:
        raise ValueError('no installed pytest in image')
    evidence = [str(executable.resolve()), sys.version, sys.implementation.name,
                sys.implementation.cache_tag, data, entries, env, config,
                Path(config).read_text() if config else None]
    portable = json.dumps(evidence, sort_keys=True).replace(os.getcwd() + '/', '<worktree>/')
    digest = hashlib.sha256(portable.encode()).hexdigest()
    return [version, digest], paths, plugins, mapped, env

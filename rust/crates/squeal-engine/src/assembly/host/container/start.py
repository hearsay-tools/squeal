# Runs after probe.py in the image, just before pytest.
# Keep user arguments out of the bootstrap and apply the project overlay only
# inside the admitted image. Isolate bytecode even across same-second edits.
import glob
import time


def own(directory, root):
    # Nothing in it lies on the mount, also not behind a link.
    def outside(path):
        real = os.path.realpath(path)
        return real != root and not real.startswith(root + '/')

    real = os.path.realpath(directory)
    if not outside(real) or root.startswith(real + '/'):
        return False
    for parent, dirs, files in os.walk(directory):
        for name in dirs + files:
            path = os.path.join(parent, name)
            if os.path.islink(path) and not (
                    outside(path) if name in files
                    else os.path.realpath(path).startswith(real + '/')):
                return False
    return True


def packages(root):
    # The folders of the image's packages. The mount can change within a second
    # and in place, so its bytecode is made anew in each run.
    prefixes = {sys.base_prefix, os.path.dirname(os.path.dirname(sys.executable))}
    found = {d for p in prefixes for d in glob.glob(p + '/lib/python3*')}
    found = sorted({*found, *site.getsitepackages()})
    return [d for d in found if os.path.isdir(d)
            and not any(d.startswith(o + '/') for o in found) and own(d, root)]


def unmoved(path, since, seen):
    # Nothing on the way to this file changed since: no folder, no link, not
    # the file. Python compares the size and a time that any program can set.
    # The kernel sets this one.
    if path not in seen:
        seen[path] = False
        up = os.path.dirname(path)
        try:
            ok = os.lstat(path).st_ctime_ns < since and (
                up == path or unmoved(up, since, seen))
            if ok and os.path.islink(path):
                to = os.path.join(os.path.realpath(up), os.readlink(path))
                ok = unmoved(os.path.normpath(to), since, seen) and unmoved(
                    os.path.realpath(path), since, seen)
        except OSError:
            ok = False
        seen[path] = ok
    return seen[path]


def identity(path):
    s = os.stat(path)
    return [s.st_dev, s.st_ino]


def usable(kept, folders, since):
    # Whether each source is still the one that its bytecode was made from.
    # What lies beside a folder of packages may change: it must be the same one.
    seen, tag = {}, '.' + sys.implementation.cache_tag
    for folder, was in folders.items():
        if identity(folder) != was or os.stat(folder).st_ctime_ns >= since:
            return False
        seen[folder] = True
        for parent, _, files in os.walk(kept + folder):
            for name in files:
                stem = os.path.join(parent[len(kept):], name.rpartition(tag)[0])
                sources = [p for p in (stem + '.py', stem) if os.path.lexists(p)]
                if not sources or not all(unmoved(p, since, seen) for p in sources):
                    return False
    return True


def bytecode(prefix, kept, root):
    # None of it is used when one package changed. A new folder begins then: a
    # run beside this one may still read and write the old one.
    known = kept + '/known.json'
    try:
        with open(known) as f:
            since, folders, name = json.load(f)
        kept += '/' + name
        ok = usable(kept, folders, since)
    except (OSError, ValueError):
        ok = False
    if not ok:
        name = '%d-%d' % (os.getpid(), time.time_ns())
        kept = os.path.dirname(known) + '/' + name
        os.makedirs(kept)
        # Before any source is read: a later change is not older than this.
        since = os.stat(kept).st_ctime_ns
        folders = {d: identity(d) for d in packages(root)}
        with open(kept + '/known.json', 'x') as f:
            json.dump([since, folders, name], f)
        os.replace(kept + '/known.json', known)
    for folder in folders:
        os.makedirs(kept + folder, exist_ok=True)
        os.makedirs(os.path.dirname(prefix + folder), exist_ok=True)
        os.symlink(kept + folder, prefix + folder)


root = os.getcwd()
cwd, runtime, logs, kept = sys.argv[1:5]
with open(logs + '/env') as f:
    overlay = json.load(f)
expected, config = sys.argv[5:7]
if probe(overlay, config or None)[0][1] != expected:
    sys.exit(86)
bytecode(logs + '/bytecode', kept, root)
os.chdir(cwd or '.')
os.environ.update(overlay)
for k in ('SQUEAL_PYTEST_FILE', 'SQUEAL_PYTEST_CHECKS'):
    os.environ.pop(k, None)
os.environ.update(
    SQUEAL_PYTEST_ROOT=root, SQUEAL_PYTEST_EVENTS=logs + '/events',
    PYTHONPYCACHEPREFIX=logs + '/bytecode', PWD=os.getcwd(),
    PYTHONPATH=os.pathsep.join(filter(None, (os.getenv('PYTHONPATH'), runtime))))
# Exit 86 belongs to the probe only before we hand off to project code.
with open(logs + '/launched', 'x'):
    pass
os.execv(sys.executable, [
    sys.executable, '-m', 'pytest', '-p', 'squeal_pytest', '--continue-on-collection-errors',
    *sys.argv[7:]])

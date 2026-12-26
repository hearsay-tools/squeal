# Runs after probe.py in the image, just before pytest.
# Keep user arguments out of the bootstrap and apply the project overlay only
# inside the admitted image. Isolate bytecode even across same-second edits.
import glob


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


def packages(kept, root):
    # The folders of the image's packages, looked through once per container.
    # Python takes a .pyc by the second and the size of its source. The mount can
    # change within both, so its bytecode is made anew in each run.
    known = kept + '/folders.json'
    try:
        with open(known) as f:
            return json.load(f)
    except (OSError, ValueError):
        prefixes = {sys.base_prefix, os.path.dirname(os.path.dirname(sys.executable))}
        found = {d for p in prefixes for d in glob.glob(p + '/lib/python3*')}
        found = sorted({*found, *site.getsitepackages()})
        found = [d for d in found if os.path.isdir(d)
                 and not any(d.startswith(o + '/') for o in found) and own(d, root)]
        os.makedirs(kept, exist_ok=True)
        with open(known + '.new', 'w') as f:
            json.dump(found, f)
        os.replace(known + '.new', known)
        return found


def bytecode(prefix, kept, root):
    for folder in packages(kept, root):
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

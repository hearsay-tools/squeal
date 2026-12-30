
# Appended to squeal_pytest.py only in a project with computed pytest_plugins.
# Once pytest has loaded the plugins, their names and origins are known without
# importing anything. Record both installed sources (normally covered only by
# the environment) and worktree candidates that could take their place.
@pytest.hookimpl(specname="pytest_collection_finish")
def pytest_plugin_inputs():
    roots = {os.path.realpath(p) for p in sys.path if isinstance(p, str)}
    for module in tuple(sys.modules.values()):
        if not isinstance(module, type(sys)):
            continue
        names = _plugin_names(vars(module).get("pytest_plugins"))
        if not names:
            continue
        source = _project_file(vars(module).get("__file__"))
        if not source:
            continue
        for name in names:
            parts = name.split(".")
            if not all(part.isidentifier() for part in parts):
                continue
            for i in range(1, len(parts) + 1):
                origin = _module_file(".".join(parts[:i]))
                if origin and os.path.realpath(origin).startswith(_ROOT):
                    _edge(None, source, os.path.realpath(origin))
                for root in roots:
                    base = os.path.join(root, *parts[:i])
                    if base.startswith(_ROOT) and not base.startswith(_PREFIXES):
                        _edge(None, source, base + ".py")
                        _edge(None, source, os.path.join(base, "__init__.py"))

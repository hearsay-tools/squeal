
# Appended to squeal_pytest.py only in a project with computed pytest_plugins.
# Once pytest has loaded the plugins, their names and origins are known without
# importing anything. Include registered conftests (a child can replace its
# parent in sys.modules) and ordinary test modules. Don't wake lazy modules.
@pytest.hookimpl(specname="pytest_collection_finish")
def pytest_plugin_inputs(session):
    roots = {os.path.realpath(p) for p in sys.path if isinstance(p, str)}
    local = [p for p in roots if (p + os.sep).startswith(_ROOT) and not p.startswith(_PREFIXES)]
    modules = (*session.config.pluginmanager.get_plugins(), *sys.modules.values())
    for module in modules:
        if type(module) is not type(sys):
            continue
        names = _plugin_names(vars(module).get("pytest_plugins"))
        if not names:
            continue
        source = _project_file(vars(module).get("__file__"))
        if source:
            for name in names:
                _plugin_inputs(source, name, local)


def _plugin_inputs(source, name, roots):
    parts = name.split(".")
    if not all(part.isidentifier() for part in parts):
        return
    for i in range(1, len(parts) + 1):
        # The environment fingerprint doesn't cover in-place source edits.
        origin = _module_file(".".join(parts[:i]))
        if origin:
            path = os.path.realpath(origin)
            if path.startswith(_ROOT):
                _edge(None, source, path)
        # An absent worktree module or package could shadow today's winner.
        for root in roots:
            base = os.path.join(root, *parts[:i])
            _edge(None, source, base + ".py")
            _edge(None, source, os.path.join(base, "__init__.py"))

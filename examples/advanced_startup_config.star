# Advanced example startup configuration for Flake Shell.
# I mean, the configuration file is based on starlark, so you may write your own one as long as
# you followed the restriction of starlark (otherwise the file does not run).

GROUPS = {
    "desktop": [
        {"name": "waybar"},
    ],
    "idle": [
        {"name": "swayidle", "args": ["-w", "-t", "300"]},
        {"name": "swaylock", "args": ["-f", "--clock"], "watch": True},
    ],
    "apps": [
        {"name": "kitty"},
        {"name": "firefox"},
    ],
}

ENABLED = ["desktop", "idle", "apps"]

def _spawn(spec):
    name = spec["name"]
    args = spec.get("args")
    watch = spec.get("watch", False)
    if args and watch:
        app(name, args = args, watch = True)
    elif args:
        app(name, args = args)
    elif watch:
        app(name, watch = True)
    else:
        app(name)

def _check_unique(groups, enabled):
    seen = {}
    for g in enabled:
        if g not in groups:
            fail("unknown group: %s" % g)
        for spec in groups[g]:
            n = spec["name"]
            if n in seen:
                fail("app %s appears in both %s and %s" % (n, seen[n], g))
            seen[n] = g

def launch(groups, enabled):
    _check_unique(groups, enabled)
    for g in enabled:
        for spec in groups[g]:
            _spawn(spec)

launch(GROUPS, ENABLED)
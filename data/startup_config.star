# This is the default startup config for FlakeShell
# If you want to modify the configuration, we recommend you to make a copy to
# ~/.local/share/flake-shell/startup_conf.star The local user-defined configuration always
# overrides the system defaults
# -------------------------------------------------------------------------------------------------
# DSL Usage:
#   app("<elf_name>")                                            # minimal invocation
#   app("<elf_name>", args = ["--flag", "val"])                  # with CLI arguments
#   app("<elf_name>", watch = True)                              # watched (auto-restart)
#   app("<elf_name>", watch = True, timeout = 10)                # restart after 10s delay
#   app("<elf_name>", watch = True, timeout = 5, attempt = 3)    # max 3 retry attempts
#   app("<elf_name>", watch = True, attempt = -1)                # unlimited retries
#
# Parameters:
#   args    - List of CLI arguments (default: [])
#   watch   - Auto-restart on exit (default: False)
#   timeout - Seconds to wait before restart, only when watch=True (default: 3)
#   attempt - Crash storm retry quota; -1=unlimited, 0=stop (default: -1)
#             Resets after 10s of stable running
# -------------------------------------------------------------------------------------------------
# This configuration is based on starlark. As long as your configuration syntax follows starlark's
# restrictions (hermetic execution, no while statement, etc.) and the DSL's usage you're good to
# go.
# -------------------------------------------------------------------------------------------------
# For IDE support, if you don't have a syntax support for Bazel/starlark, remember that starlark is
# dialect of Python.

GROUPS = {
    "wayland_infra": [
        {
            "name": "flake-sni-server",
            "watch": True,
            "attempt": -1
        },
        {
            "name": "polkit-agent-flake",
            "watch": True,
            "attempt": -1
        },
        {
            # Flake Personalization Manager may be self activated so there is no need to watch it.
            # Also don't worry if multiple instance may be launched -- It has singleton.
            "name": "flake-personalization-manager",
            "watch": False
        }
    ],
    "shell_basic": [
        {
            "name": "husky-panel",
            "watch": True,
            "attempt": -1
        },
        {
            "name": "flake-desktop-panel",
            "watch": True,
            "attempt": -1
        },
        {
            "name": "flake-dock",
            "watch": True,
            "attempt": -1
        },
    ],
}

ENABLED = ["wayland_infra", "shell_basic"]

def _spawn(spec):
    app(
        spec["name"],
        args = spec.get("args", []),
        watch = spec.get("watch", False),
        timeout = spec.get("timeout", 3),
        attempt = spec.get("attempt", -1),
    )

def _check_unique(groups, enabled):
    seen = {}
    for g in enabled:
        if g not in groups:
            fail("Unknown group: %s" % g)
        for spec in groups[g]:
            n = spec["name"]
            if n in seen:
                fail("App %s appears in both %s and %s" % (n, seen[n], g))
            seen[n] = g

def launch(groups, enabled):
    _check_unique(groups, enabled)
    for g in enabled:
        for spec in groups[g]:
            _spawn(spec)

launch(GROUPS, ENABLED)

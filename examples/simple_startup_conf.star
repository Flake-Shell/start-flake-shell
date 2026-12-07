# Example startup configuration for Flake Shell
#
# This file defines which applications should be launched at startup.
# Place this file at:
#   - System-wide: /usr/local/share/flake-shell/startup_conf.star
#   - User-local:  ~/.local/share/flake-shell/startup_conf.star
#
# User-local config always overrides system-wide entries with the same app name.
#
# DSL:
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

app("kitty")
app("firefox")
app("waybar")
app("swayidle", args = ["-w", "-t", "300"])
app("swaylock", args = ["-f", "--clock"], watch = True)
app("swaybg", args = ["-i", "/usr/share/backgrounds/default.jpg"], watch = True, timeout = 5, attempt = 3)

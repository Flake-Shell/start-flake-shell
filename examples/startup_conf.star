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
#   app("<elf_name>")                           # minimal invocation
#   app("<elf_name>", args = ["--flag", "val"])  # with CLI arguments
#   app("<elf_name>", watch = True)              # watched (auto-restart on exit)
#   app("<elf_name>", args = [...], watch = True) # both

app("kitty")
app("firefox")
app("waybar")
app("swayidle", args = ["-w", "-t", "300"])
app("swaylock", args = ["-f", "--clock"], watch = True)

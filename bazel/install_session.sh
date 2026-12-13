#!/usr/bin/env bash
# Installs flake-shell-session, the display manager session that runs start-flake-shell on
# flakewm. Run it through Bazel:
#
#   bazel run //:install_session -- [options]
#   bazel build //:install_session && sudo bazel-bin/install_session [options]
#
# Options:
#   --prefix=DIR   installation prefix (default: /usr/local); start-flake-shell must be
#                  installed under the same prefix
#   --destdir=DIR  stage the files under DIR, as DESTDIR does for make
set -euo pipefail

prefix=/usr/local
destdir=
for arg in "$@"; do
  case "$arg" in
    --prefix=*) prefix="${arg#*=}" ;;
    --destdir=*) destdir="${arg#*=}" ;;
    -h|--help) sed -n '2,12s/^# \{0,1\}//p' "$0"; exit 0 ;;
    *) echo "install_session: unknown option: $arg" >&2; exit 64 ;;
  esac
done

# `bazel run` starts us inside the runfiles tree; bazel-bin/install_session does not.
runfiles="${RUNFILES_DIR:-$0.runfiles}"
src="$runfiles/_main/session"
if [[ ! -f "$src/flake-shell-session" ]]; then
  echo "install_session: no session files found in $src; run this through Bazel (see above)" >&2
  exit 1
fi

# `bazel run` runs us from the runfiles; resolve relative paths against the
# directory Bazel was started in.
resolve() {
  case "$1" in
    /*|'') printf '%s' "$1" ;;
    *) printf '%s/%s' "${BUILD_WORKING_DIRECTORY:-$PWD}" "$1" ;;
  esac
}
destdir="$(resolve "$destdir")"
root="$destdir$prefix"

# Copies $1 to $3 with mode $2, filling in the installation prefix.
install_with_prefix() {
  mkdir -p "$(dirname "$3")"
  sed "s|@PREFIX@|$prefix|g" "$1" > "$3"
  chmod "$2" "$3"
}

install_with_prefix "$src/flake-shell-session" 755 "$root/bin/flake-shell-session"
install_with_prefix "$src/session" 755 "$root/lib/flake-shell-session/session"
install_with_prefix "$src/flake-shell.desktop" 644 "$root/share/wayland-sessions/flake-shell.desktop"
install_with_prefix "$src/flakeshell-portals.conf" 644 \
  "$root/share/xdg-desktop-portal/flakeshell-portals.conf"

echo "Installed flake-shell-session to $root"

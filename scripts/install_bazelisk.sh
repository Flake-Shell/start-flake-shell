#!/usr/bin/env bash
# Installs Bazelisk as `bazel` (default: /usr/local/bin/bazel). Bazelisk runs
# the Bazel version in .bazelversion. For distributions without a recent
# Bazel package (Debian, Ubuntu, Arch Linux ARM) and for CI.
#
# Usage: scripts/install_bazelisk.sh [DIR]
set -euo pipefail

version=v1.31.0
dir="${1:-/usr/local/bin}"

case "$(uname -m)" in
  x86_64 | amd64) arch=amd64 ;;
  aarch64 | arm64) arch=arm64 ;;
  *) echo "install_bazelisk: unsupported architecture $(uname -m)" >&2; exit 1 ;;
esac

url="https://github.com/bazelbuild/bazelisk/releases/download/$version/bazelisk-linux-$arch"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

fetch() {
  if command -v curl >/dev/null; then curl -fsSL -o "$2" "$1"; else wget -qO "$2" "$1"; fi
}
fetch "$url" "$tmp/bazel"
fetch "$url.sha256" "$tmp/bazel.sha256"
(cd "$tmp" && echo "$(cut -d' ' -f1 bazel.sha256)  bazel" | sha256sum -c --quiet)

install -Dm755 "$tmp/bazel" "$dir/bazel"
echo "Installed Bazelisk $version as $dir/bazel"

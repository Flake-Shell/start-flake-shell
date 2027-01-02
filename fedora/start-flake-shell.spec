%global app_name    start-flake-shell
%global app_version 1.0.7

Name:           %{app_name}
Version:        %{app_version}
Release:        2%{?dist}
Summary:        Startup application launcher and watcher for Flake Shell
License:        GPL-3.0-or-later
URL:            https://github.com/Flake-Shell/start-flake-shell

Source0:        %{app_name}-%{app_version}.tar.gz

# Bazel builds without -g, so there is nothing for a debuginfo package.
%global debug_package %{nil}

# Built with Bazel, which Fedora does not package: put bazel (or Bazelisk,
# see scripts/install_bazelisk.sh) on PATH first. Bazel downloads the Rust
# toolchain and the crates of Cargo.lock itself, so the build needs network
# access.
BuildRequires:  gcc
BuildRequires:  pkgconf-pkg-config

# The default configuration starts husky-panel.
Recommends:     husky-panel

%description
start-flake-shell reads a Starlark startup configuration, launches the
session's applications, and watches them: when the session process exits it
brings the whole session down. It is the session entry point of Flake Shell.

%package session
Summary:        Flake Shell session on the flakewm compositor
BuildArch:      noarch
# flakewm is not packaged by Fedora; build it from
# https://github.com/Flake-Shell/flake-wm first.
Requires:       %{name} = %{version}-%{release}
Requires:       flakewm
Requires:       dbus
Requires:       xdg-desktop-portal-gtk

%description session
A display manager session that runs flakewm with start-flake-shell as its
session process. Run `start-flake-shell --quit` to log out: it stops every
application, then the compositor.

%prep
%autosetup -n %{app_name}-%{app_version}

%build
bazel build --config=release //:install //:install_session

%install
bazel run --config=release //:install -- --prefix=%{_prefix} --destdir=%{buildroot}
bazel run --config=release //:install_session -- --prefix=%{_prefix} --destdir=%{buildroot}

%files
%license COPYING
%doc README.md README.zh.md
%{_bindir}/start-flake-shell
%{_datadir}/flake-shell/
%doc %{_defaultdocdir}/%{name}/examples/

%files session
%{_bindir}/flake-shell-session
%dir %{_prefix}/lib/flake-shell-session
%{_prefix}/lib/flake-shell-session/session
%{_datadir}/wayland-sessions/flake-shell.desktop
%{_datadir}/xdg-desktop-portal/flakeshell-portals.conf

%changelog
* Sat Jan 02 2027 CharOfString <root@charofstring.cc> - 1.0.7-2
- Initial Fedora RPM packaging, tracking the Debian revision numbering.

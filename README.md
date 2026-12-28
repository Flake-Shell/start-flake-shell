# Start Flake Shell
The launcher that kick-starts *Flake Shell*.

## Built With
- **Rust 2024**: https://doc.rust-lang.org/edition-guide/rust-2024/index.html
- **Starlark-Rust**: https://github.com/facebook/starlark-rust
- **Anyhow**: https://github.com/dtolnay/anyhow
- **Bazel w/ `rules_rust`**: https://github.com/bazelbuild/rules_rust

## Getting Started
### Installing a Release
Every [release](https://github.com/Flake-Shell/start-flake-shell/releases) carries packages for amd64 (x86_64) and arm64 (aarch64):

| Distribution | Package |
|---|---|
| Debian 13 | `start-flake-shell_<version>+debian13_<arch>.deb` |
| Ubuntu 26.04 | `start-flake-shell_<version>+ubuntu26.04_<arch>.deb` |
| Arch Linux | `start-flake-shell-<version>-<arch>.pkg.tar.zst` |

Each also comes with `flake-shell-session` (`flake-shell-session_<version>+<distribution>_all.deb`, `flake-shell-session-<version>-any.pkg.tar.zst`), a display manager session that runs start-flake-shell on the flakewm compositor; see [Flake Shell Session](#flake-shell-session).

```sh
sudo apt install ./start-flake-shell_*.deb          # Debian, Ubuntu
sudo pacman -U ./start-flake-shell-*.pkg.tar.zst    # Arch Linux
```

### Building
start-flake-shell builds with Bazel. You need:
* Bazel 9.3.3, the version in `.bazelversion`. [Bazelisk](https://github.com/bazelbuild/bazelisk) picks it up by itself;
* `scripts/install_bazelisk.sh` installs Bazelisk as `bazel`. The Arch Linux `bazel` package only works while its version matches `.bazelversion`.
* A C compiler (`build-essential` on Debian and Ubuntu, `base-devel` on Arch Linux), which Bazel links with.

Bazel downloads the Rust toolchain and the crates in `Cargo.lock` itself, so no Rust installation is needed.

```sh
bazel build --config=release //:start-flake-shell   # the launcher, in bazel-bin/
bazel test //...                                     # the tests
bazel run --config=release //:install -- --prefix=/usr/local
```

`//:install` takes `--prefix=DIR` (default `/usr/local`) and `--destdir=DIR`. It also installs the default configuration to `<prefix>/share/flake-shell/startup_conf.star`, but start-flake-shell only reads it from `/usr/share`, so use `--prefix=/usr` if you want it used. To install as root without running Bazel as root:
```sh
bazel build --config=release //:install && sudo bazel-bin/install --prefix=/usr/local
```

To build the distribution packages yourself:
```sh
cd arch && makepkg -si                  # Arch Linux
dpkg-buildpackage -us -uc -b            # Debian, Ubuntu (needs debhelper and bazel on PATH)
```

### FreeBSD package

On FreeBSD 15 (amd64), the package installs the launcher, its system startup configuration and configuration examples. A FlakeWM display-manager session requires a separate FreeBSD port of the compositor.

```sh
pkg install rust bash
./build-freebsd
pkg add dist/start-flake-shell-*-freebsd15-amd64.pkg
```

## Usage
start-flake-shell reads two configuration files:

| Scope | Path |
|---|---|
| System-wide | `/usr/share/flake-shell/startup_conf.star` (Linux), `/usr/local/share/flake-shell/startup_conf.star` (FreeBSD) |
| User | `~/.local/share/flake-shell/startup_conf.star` |

The packages install a system-wide configuration ([`data/startup_config.star`](./data/startup_config.star)) that starts `flake-sni-server`, then `husky-panel`, and restarts them whenever they exit. To change it, copy it to the user path and edit the copy. Either file may be missing, but not both. Applications are launched one by one in the order the files list them, system-wide ones first: each waits until the process before it has been created, so the groups of the default configuration start one after another, in the order of `ENABLED`. This does not wait for a program to finish initializing, and one that fails to start is reported and skipped. A user entry with the same application name replaces the system-wide one.

Run `start-flake-shell` from your compositor's autostart, or log in to the [Flake Shell session](#flake-shell-session). It stays in the foreground until every application it launched has exited, or until it is asked to shut down:

| Command or event | Effect |
|---|---|
| `start-flake-shell --quit` | Shuts down the running start-flake-shell of this user. |
| `SIGTERM`, `SIGINT` or `SIGHUP` | Shuts down. A second signal kills the applications at once. |
| `--exit-with-pid PID` given, and process `PID` exits | Shuts down. |
| `--session-manager` given, and `Logout` of `org.mate.SessionManager` is called on the session bus | Shuts down. This is how flake-top-panel and Husky-Panel log out. Only use it where the session ends once start-flake-shell exits. |

Shutting down stops restarting applications and sends `SIGTERM` to each of them, along with every process it started, then `SIGKILL` to whatever is still running 5 seconds later.

If the user configuration has an error, it is reported and ignored, and the system-wide configuration is used alone.

### Configuration
Each application is declared with one `app()` call:
```python
app("kitty")
app("swayidle", args = ["-w", "-t", "300"])
app("swaylock", args = ["-f", "--clock"], watch = True)
app("swaybg", args = ["-i", "/usr/share/backgrounds/default.jpg"], watch = True, timeout = 5, attempt = 3)
```

| Parameter | Default | Meaning |
|---|---|---|
| `name` | (required) | The program to run, looked up on `PATH`. |
| `args` | `[]` | Its arguments, passed as they are (no shell). |
| `watch` | `False` | Restart the program whenever it exits. |
| `timeout` | `3` | With `watch`: seconds to wait before restarting. |
| `attempt` | `-1` | With `watch`: how many restarts are allowed during a crash storm; `-1` means unlimited. |

A crash storm is 3 or more exits within 10 seconds. Each restart during a crash storm uses one attempt; once none are left, the program is not restarted again. A run of 10 seconds or longer restores the full budget.

The configuration is a full Starlark program, so variables, functions, loops and `fail()` all work. See [`examples/simple_startup_conf.star`](./examples/simple_startup_conf.star) and [`examples/advanced_startup_config.star`](./examples/advanced_startup_config.star); packages install them to `/usr/share/doc/start-flake-shell/examples`.

### Flake Shell Session
The `flake-shell-session` package adds a **Flake Shell** session to the display manager. It starts the flakewm compositor with start-flake-shell as its session process, so the session lives exactly as long as start-flake-shell:
* **Log out** from flake-top-panel or Husky-Panel, or with `start-flake-shell --quit` (bind it to a key in flakewm, for instance): the applications are shut down, then flakewm, and the display manager comes back.
* If **flakewm exits or crashes**, start-flake-shell shuts the applications down instead of restarting them without a display.

To install it from source, install start-flake-shell under the same prefix, then:
```sh
bazel run //:install_session -- --prefix=/usr --destdir=DIR
```

## Development
Cargo works as well for day-to-day development (`cargo build`, `cargo test`). Before opening a merge request, run the same checks as the CI:
```sh
./mr-test
```

It runs, and you can also run one by one:

| Command | Checks |
|---|---|
| `./lint-code` | clippy, warnings as errors (`bazel build --config=clippy //...` with Bazel) |
| `./format-code [--check]` | rustfmt (`bazel build --config=rustfmt //...` with Bazel) |
| `./update-header [--check]` | the license header of every Rust file |
| `bazel build //...`, `bazel test //...` | the Bazel build and the tests |

### Releasing
```sh
./bump-version 1.2.3-flake2
git commit -sam 'bump: 1.2.3-flake2'
git tag -a 1.2.3-flake2
git push origin main 1.2.3-flake2
git push gitee main 1.2.3-flake2
```

`./bump-version` sets the version in `Cargo.toml`, `MODULE.bazel`, `debian/changelog` and `arch/PKGBUILD` (and their lockfiles), and writes the commits since the last release into `debian/changelog`. Pushing a tag builds every package and publishes them on a GitHub Release, whose notes list the commits since the previous tag by type.

## Contributing
Please read [CONTRIBUTING.md](CONTRIBUTING.md).

### Top contributors
<a href="https://github.com/Flake-Shell/start-flake-shell/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=Flake-Shell/start-flake-shell" alt="contrib.rocks image" />
</a>

## License
Distributed under the GNU GENERAL PUBLIC LICENSE Version 3 or later. See `COPYING` for more information.

## Contact
To contact me, please utilize the issue.

## Acknowledgments
* **starlark-rust**: Meta Platforms, Inc.
* **anyhow**: David Tolnay.
* **rules_rust**: The Bazel Authors.

### Template & Reference
* [Best-README-Template](https://github.com/othneildrew/Best-README-Template.git)

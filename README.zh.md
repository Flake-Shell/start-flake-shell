# Start Flake Shell
Flake Shell的桌面启动器。

## 依赖
- **Rust 2024**: https://doc.rust-lang.org/edition-guide/rust-2024/index.html
- **Starlark-Rust**: https://github.com/facebook/starlark-rust
- **Anyhow**: https://github.com/dtolnay/anyhow
- **Bazel w/ `rules_rust`**: https://github.com/bazelbuild/rules_rust

## 快速上手
### 安装发布版
每个 [Release](https://github.com/Flake-Shell/start-flake-shell/releases) 都附带 amd64（x86_64）和 arm64（aarch64）的软件包：

| 发行版 | 软件包 |
|---|---|
| Debian 13 | `start-flake-shell_<版本>+debian13_<架构>.deb` |
| Ubuntu 26.04 | `start-flake-shell_<版本>+ubuntu26.04_<架构>.deb` |
| Arch Linux | `start-flake-shell-<版本>-<架构>.pkg.tar.zst` |

每个发行版还附带 `flake-shell-session`（`flake-shell-session_<版本>+<发行版>_all.deb`、`flake-shell-session-<版本>-any.pkg.tar.zst`），这是一个在 flakewm 合成器上运行 start-flake-shell 的显示管理器会话，见 [Flake Shell 会话](#flake-shell-会话)。

```sh
sudo apt install ./start-flake-shell_*.deb          # Debian、Ubuntu
sudo pacman -U ./start-flake-shell-*.pkg.tar.zst    # Arch Linux
```

### 构建
start-flake-shell 使用 Bazel 构建，需要：
* Bazel 9.3.3，即 `.bazelversion` 中的版本。[Bazelisk](https://github.com/bazelbuild/bazelisk) 会自动使用该版本；`scripts/install_bazelisk.sh` 会把 Bazelisk 安装为 `bazel`。Arch Linux 的 `bazel` 软件包仅在其版本与 `.bazelversion` 一致时可用。
* C 编译器（Debian、Ubuntu 上为 `build-essential`，Arch Linux 上为 `base-devel`），Bazel 用它链接。

Bazel 会自行下载 Rust 工具链和 `Cargo.lock` 中的 crate，无需另装 Rust。

```sh
bazel build --config=release //:start-flake-shell   # 启动器，输出在 bazel-bin/
bazel test //...                                     # 测试
bazel run --config=release //:install -- --prefix=/usr/local
```

`//:install` 接受 `--prefix=DIR`（默认 `/usr/local`）和 `--destdir=DIR`。它还会把默认配置安装到 `<prefix>/share/flake-shell/startup_conf.star`，但 start-flake-shell 只从 `/usr/share` 读取，所以要让它生效请使用 `--prefix=/usr`。如需以 root 身份安装、但不以 root 运行 Bazel：
```sh
bazel build --config=release //:install && sudo bazel-bin/install --prefix=/usr/local
```

自行构建发行版软件包：
```sh
cd arch && makepkg -si                  # Arch Linux
dpkg-buildpackage -us -uc -b            # Debian、Ubuntu（需要 debhelper，且 PATH 中有 bazel）
```

### FreeBSD 安装包

FreeBSD 15（amd64）安装包提供启动器、系统启动配置和示例。要在登录管理器中启动 FlakeWM 会话，还需要该合成器的 FreeBSD 移植。

```sh
pkg install rust bash
./build-freebsd
pkg add dist/start-flake-shell-*-freebsd15-amd64.pkg
```

## 如何使用
start-flake-shell 读取两个配置文件：

| 范围 | 路径 |
|---|---|
| 系统级 | `/usr/share/flake-shell/startup_conf.star` (Linux), `/usr/local/share/flake-shell/startup_conf.star` (FreeBSD) |
| 用户级 | `~/.local/share/flake-shell/startup_conf.star` |

软件包会安装一份系统级配置（[`data/startup_config.star`](./data/startup_config.star)），它会先启动 `flake-sni-server`，再启动 `husky-panel`，并在它们退出时重新启动。如需修改，请把它复制到用户级路径后修改副本。两个文件可以缺少其一，但不能都没有。应用按文件中列出的顺序逐个启动，系统级的在前：前一个进程创建成功后才启动下一个，因此默认配置中的各组会按 `ENABLED` 的顺序依次启动。这里不会等待程序完成初始化；启动失败的应用会报告错误并跳过。用户配置中与系统配置同名的应用会替换系统配置中的那一项。

在合成器的自启动中运行 `start-flake-shell`，或登录 [Flake Shell 会话](#flake-shell-会话)。它会一直在前台运行，直到它启动的所有应用都退出，或被要求关闭：

| 命令或事件 | 效果 |
|---|---|
| `start-flake-shell --quit` | 关闭当前用户正在运行的 start-flake-shell。 |
| `SIGTERM`、`SIGINT` 或 `SIGHUP` | 关闭。再收到一次信号会立即强制结束所有应用。 |
| 指定了 `--exit-with-pid PID`，且进程 `PID` 退出 | 关闭。 |
| 指定了 `--session-manager`，且会话总线上的 `org.mate.SessionManager` 被调用 `Logout` | 关闭。flake-top-panel 和 Husky-Panel 就是这样注销的。仅用于 start-flake-shell 退出后会话随之结束的场合。 |

关闭时不再重启应用，并向每个应用及其启动的所有进程发送 `SIGTERM`；5 秒后仍在运行的进程会收到 `SIGKILL`。

如果用户级配置有错误，会报告错误并忽略它，只使用系统级配置。

### 配置
每个应用用一次 `app()` 调用声明：
```python
app("kitty")
app("swayidle", args = ["-w", "-t", "300"])
app("swaylock", args = ["-f", "--clock"], watch = True)
app("swaybg", args = ["-i", "/usr/share/backgrounds/default.jpg"], watch = True, timeout = 5, attempt = 3)
```

| 参数 | 默认值 | 含义 |
|---|---|---|
| `name` | （必填） | 要运行的程序，从 `PATH` 中查找。 |
| `args` | `[]` | 程序参数，原样传入（不经过 shell）。 |
| `watch` | `False` | 程序每次退出后都重新启动。 |
| `timeout` | `3` | 开启 `watch` 时：重新启动前等待的秒数。 |
| `attempt` | `-1` | 开启 `watch` 时：崩溃风暴期间允许重启的次数；`-1` 表示不限。 |

崩溃风暴指 10 秒内退出 3 次或更多。崩溃风暴期间每次重启消耗一次次数；次数用完后不再重启该程序。程序连续运行 10 秒或更久后，次数恢复为初始值。

配置文件是完整的 Starlark 程序，可以使用变量、函数、循环和 `fail()`。示例见 [`examples/simple_startup_conf.star`](./examples/simple_startup_conf.star) 和 [`examples/advanced_startup_config.star`](./examples/advanced_startup_config.star)；软件包会把它们安装到 `/usr/share/doc/start-flake-shell/examples`。

### Flake Shell 会话
`flake-shell-session` 软件包会在显示管理器中添加 **Flake Shell** 会话。它启动 flakewm 合成器，并以 start-flake-shell 作为会话进程，因此会话的生命周期与 start-flake-shell 完全一致：
* **注销**：在 flake-top-panel 或 Husky-Panel 中点击注销，或运行 `start-flake-shell --quit`（例如在 flakewm 中绑定到快捷键）。应用会先被关闭，然后是 flakewm，之后回到显示管理器。
* 如果 **flakewm 退出或崩溃**，start-flake-shell 会关闭所有应用，而不是在没有显示的情况下不断重启它们。

从源码安装时，先把 start-flake-shell 安装到相同的前缀下，然后运行：
```sh
bazel run //:install_session -- --prefix=/usr --destdir=DIR
```

## 开发
日常开发也可以用 Cargo（`cargo build`、`cargo test`）。提交合并请求前，请运行与 CI 相同的检查：
```sh
./mr-test
```

它会运行以下检查，也可以单独运行：

| 命令 | 检查内容 |
|---|---|
| `./lint-code` | clippy，警告视为错误（Bazel 下为 `bazel build --config=clippy //...`） |
| `./format-code [--check]` | rustfmt（Bazel 下为 `bazel build --config=rustfmt //...`） |
| `./update-header [--check]` | 每个 Rust 文件的许可证头 |
| `bazel build //...`、`bazel test //...` | Bazel 构建与测试 |

### 发布
```sh
./bump-version 1.2.3-flake2
git commit -sam 'bump: 1.2.3-flake2'
git tag -a 1.2.3-flake2
git push origin main 1.2.3-flake2
git push gitee main 1.2.3-flake2
```

`./bump-version` 会修改 `Cargo.toml`、`MODULE.bazel`、`debian/changelog` 和 `arch/PKGBUILD` 中的版本号（以及相应的锁文件），并把上次发布以来的提交写入 `debian/changelog`。推送 tag 后会构建所有软件包并发布到 GitHub Release，Release 说明按类型列出自上一个 tag 以来的提交。

## 参与贡献
请阅读 [CONTRIBUTING.md](CONTRIBUTING.md)。

### 主要贡献者
<a href="https://github.com/Flake-Shell/start-flake-shell/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=Flake-Shell/start-flake-shell" alt="contrib.rocks image" />
</a>

## 许可证
以 GNU 通用公共许可证第 3 版或更高版本（GPL-3.0-or-later）发布。详见 `COPYING`。

## 联系
如需联系，请使用 issue。

## 致谢
* **starlark-rust**：Meta Platforms, Inc.
* **anyhow**：David Tolnay。
* **rules_rust**：The Bazel Authors。

### 模板与参考
* [Best-README-Template](https://github.com/othneildrew/Best-README-Template.git)

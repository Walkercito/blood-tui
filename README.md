<div align="center">

<img src="docs/images/icon.svg" alt="blood-tui icon" width="128">

# blood-tui

`blood-tui` is the terminal UI for
[`blood-core`](https://github.com/Walkercito/blood-core) (`bc`).

A fork of [`hc-tui`](https://github.com/followcat/hc-tui), changed to speak
blood-core and to carry its name. Run coding agents locally, inside Docker
containers, on headless servers, or over plain SSH.

[![Version](https://img.shields.io/badge/version-v0.2.0-0f6b5f)](https://github.com/Walkercito/blood-tui/tags)
[![CI](https://github.com/Walkercito/blood-tui/actions/workflows/ci.yml/badge.svg)](https://github.com/Walkercito/blood-tui/actions/workflows/ci.yml)
[![Rust 2024](https://img.shields.io/badge/rust-edition%202024-b7410e)](Cargo.toml)
[![Zig 0.16.0](https://img.shields.io/badge/zig-0.16.0-f7a41d)](tools/install-zig.sh)
[![License](https://img.shields.io/badge/license-Apache--2.0-3776AB)](LICENSE)

[Install](#start) · [Keys](docs/keys.md) · [Skill](skills/blood-tui/SKILL.md) · [Compatibility](docs/compatibility.md) · [Rules](AGENTS.md)

</div>

## What it does

- **Terminals and agents in one view.** A zero-config sidebar shows local and
  remote spaces, Git branches, worktrees, and live agent status.
- **Tabs, splits, floats and peek.** Arrange terminals in tabs and panes, zoom
  one pane, or inspect an agent in an observe-only overlay.
- **Quick Preview.** Open files from links in the terminal: code and text with
  search and wrap, inline images, audio waveforms, and HTML reports.
- **Other machines.** Attach over SSH, inside a local Docker container, or
  inside a container on a remote SSH host.
- **Made for agents.** `blood-tui --skill` prints the manual for coding agents.
  Panes report terminal ids and labels through `blood-core`.
- **One core API.** The terminal, the sidebar, and your programs use the same
  `bc` protocol generation 1. Optional capabilities are read from `hello`.
- **One binary.** One file for the UI. The core is one `bc` file.

## Start

Linux only (x86_64 or aarch64). Install `blood-core` (`bc`) and `blood-tui`:

```bash
curl -fsSL https://raw.githubusercontent.com/Walkercito/blood-tui/main/scripts/install.sh | sh
blood-tui
```

The script checks the SHA-256 of the release and puts `blood-tui` in
`~/.local/bin`. When `bc` is missing on `PATH`, in the install directory, or in
`~/.local/bin`, it runs the
[blood-core installer](https://github.com/Walkercito/blood-core). Set
`BLOOD_TUI_SKIP_CORE=1` to skip that step.

```bash
blood-tui                          # local session, starts a local bc core if needed
blood-tui --session work           # another account session
blood-tui --remote host-a          # over SSH, using bc connect there
blood-tui --remote docker://dev    # inside a local Docker container
blood-tui --skill                  # print the agent manual
```

See [docs/install.md](docs/install.md) for upgrades, Nix, mise, and manual
installs.

### From source

Requires stable Rust (edition 2024) and Zig 0.16.0 on `PATH` (or `ZIG=`).
Zig compiles `libghostty-vt` from the pinned `vendor/ghostty` submodule.

```bash
git clone --recursive https://github.com/Walkercito/blood-tui.git
cd blood-tui
cargo build --release -p blood-tui
./target/release/blood-tui --help
```

## Commands and keys

| Command | What it does |
|---|---|
| `blood-tui` | Open the terminal UI |
| `blood-tui --session NAME` | Use session `NAME` (`BC_SESSION` or `default`) |
| `blood-tui --remote TARGET` | Connect to SSH, `docker://`, or `ssh+docker://` |
| `blood-tui --skill` | Print the coding-agent manual |
| `blood-tui --upgrade` | Run the installer in place, then restart |

Default prefix is `Ctrl+B`. Configuration can change the prefix and bindings.

| Keys | Action |
|---|---|
| `Ctrl+B q` | Detach; `bc` and the terminals keep running |
| `Ctrl+B w` | Navigate workspaces |
| `Ctrl+B c` | New tab |
| `Ctrl+B v`, `Ctrl+B -` | Split right, split down |
| `Ctrl+B h/j/k/l` | Move focus between panes |
| `Ctrl+B z` | Zoom or unzoom a pane |
| `Ctrl+B b` | Show or hide the sidebar |
| `Ctrl+B [ ` | Copy mode |
| `Ctrl+B m` | Machines popup |
| `Ctrl+B s` | Settings |
| `Ctrl+B u` | Release notes and upgrade |
| `Ctrl+B ?` | Search active key bindings |
| `Ctrl+Click` | Quick Preview a file link |

Full reference: [docs/keys.md](docs/keys.md).

## Configuration

`blood-tui` keeps its UI settings in `~/.config/blood-tui/config.toml`.
`blood-core` keeps its own settings in `~/.config/blood-core/config.toml`.
Both files are read again when they change.

| Variable | What for |
|---|---|
| `BC_SESSION` | Selects a separate core session |
| `BC_SOCKET` | Where the core listens |
| `BC_TERMINAL_ID` | The calling terminal id inside `bc` |
| `BC_TERMINAL_SOCKET` | The calling terminal's core socket |
| `BLOOD_TUI_INSTALL_DIR` | Install directory for `--upgrade` |
| `BLOOD_TUI_NO_UPDATE_CHECK` | Disables the daily release check |
| `BLOOD_TUI_ALLOW_NESTED` | Allows starting inside the same core's terminal |

## Compatibility

`blood-tui` speaks protocol generation 1 to `blood-core`. It discovers optional
capabilities from `hello.result.features`: absent Git facts fall back to a
`machine.exec` probe, absent hostname facts fall back locally, and image paste
uses `terminal.put` when `put_chunks` is not advertised. See
[docs/compatibility.md](docs/compatibility.md).

## Quality

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
sh scripts/test-install.sh
```

Tests use scratch sessions and temporary XDG directories. Never point them at a
real `bc` session.

## Layout

```
crates/blood-tui/     the terminal UI
crates/blood-proto/   JSON-RPC client, endpoints and protocol types
crates/blood-vt/      safe VT adapter over libghostty-vt
skills/blood-tui/     the coding-agent manual
scripts/              installer and checks
docs/                 guides and design notes
```

## License

[Apache-2.0](LICENSE), with [NOTICE](NOTICE). Code derived from `herdr`,
`herdr-app` and `herdr-core` keeps its source notice. `blood-tui` is a fork of
`hc-tui` and is not affiliated with the Herdr project.

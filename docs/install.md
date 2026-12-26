# Install, upgrade, uninstall

blood-tui is a single binary. It talks to the `bc` core: see
[blood-core](https://github.com/Walkercito/blood-core).

| Platform | Archive target |
|---|---|
| Linux x86_64 | `x86_64-unknown-linux-musl` (static) |
| Linux aarch64 | `aarch64-unknown-linux-musl` (static) |
| macOS arm64 | `aarch64-apple-darwin` |
| macOS Intel | `x86_64-apple-darwin` |

## Install script

```sh
curl -fsSL https://raw.githubusercontent.com/Walkercito/blood-tui/main/scripts/install.sh | sh
```

The same script is attached to every release, at
`https://github.com/Walkercito/blood-tui/releases/latest/download/install.sh`.

The script (`scripts/install.sh`):

1. picks the archive for your OS and architecture, and stops with a message if there isn't one;
2. finds the latest release, or uses the one in `BLOOD_TUI_VERSION` (`v0.1.0` or `0.1.0`);
3. downloads `blood-tui-<version>-<target>.tar.gz` and `sha256sums.txt` over HTTPS;
4. checks the archive's checksum, and installs nothing if it doesn't match;
5. moves the binary into `${BLOOD_TUI_INSTALL_DIR:-$HOME/.local/bin}`. It doesn't use sudo;
6. looks for `bc` on `PATH`, in the install dir and in `~/.local/bin`. When it's missing everywhere, the script
   runs the official core installer: `curl -fsSL https://raw.githubusercontent.com/Walkercito/blood-core/main/install.sh | sh`. Set
   `BLOOD_TUI_SKIP_CORE=1` to skip this step. If the core installer fails, blood-tui stays installed and the script
   prints the command to run later.

It tells you if the install directory isn't on your `PATH`. The checksum uses `sha256sum`, `shasum` or `openssl`,
whichever is available.

Once `bc` is installed you don't start it yourself: `blood-tui` starts a local core when it needs one. See
[troubleshooting](troubleshooting.md) for when it does and doesn't.

## mise

```sh
mise use -g github:Walkercito/blood-tui
```

mise installs blood-tui from this repository's GitHub releases. It does not install the `bc` core; use the script above
when `bc` is missing. To move an existing pin, see [Upgrade](#upgrade).

## Nix

```sh
nix run github:Walkercito/blood-tui             # try it
nix profile add github:Walkercito/blood-tui     # install it
```

Linux only, x86_64 and aarch64: the flake has no macOS package yet, so use another way to install there. It builds
blood-tui from source, which takes a few minutes. Append a tag, such as `github:Walkercito/blood-tui/v0.1.59`, to stay on one
release. It does not install the `bc` core; nixpkgs has it as `blood-core`.

## Manual install

From the [Releases page](https://github.com/Walkercito/blood-tui/releases), download
`blood-tui-<version>-<target>.tar.gz` and `sha256sums.txt`, then:

```sh
sha256sum --check sha256sums.txt --ignore-missing   # or: shasum -a 256 -c sha256sums.txt
tar -xzf blood-tui-*-*.tar.gz
mv blood-tui ~/.local/bin/
```

The archive also contains `LICENSE`, `NOTICE` and a short `README.md`.

## Upgrade

How you upgrade depends on how blood-tui was installed. `blood-tui --upgrade` checks: on a package-managed install or a
dev build it refuses before anything runs and prints the command to use instead. An explicit `BLOOD_TUI_INSTALL_DIR` is
taken as your own choice and runs the installer as asked.

### Install script and manual installs

```sh
blood-tui --upgrade
```

`--upgrade` runs the install script again for the latest release, with its progress on your terminal, and asks you to
restart blood-tui. Set `BLOOD_TUI_VERSION=v<version>` first to move to a specific release, newer or older. Clients that are
already running keep the old version until you restart them. `--upgrade` installs into the directory of the running
binary (`BLOOD_TUI_INSTALL_DIR` overrides it), so the command upgrades the binary you run.

Inside the client, `prefix+u` (or a click on the `↑v…` badge) opens the update card with the release notes of every
newer release. `↵ update` runs the same installer locally, even when the client is attached to a remote host, checks
that `blood-tui --version` reports the new version, and then `↵ restart` re-executes the installed binary in place. The
card offers `↵ update` only when the install directory is writable; otherwise it shows the command to run by hand. On
a package-managed install the card never offers `↵ update` and names the package manager's own command instead.

### mise

```sh
mise upgrade --bump github:Walkercito/blood-tui
```

`--bump` rewrites an exact version pin; a plain `mise upgrade` stays inside the version the config asks for and can
do nothing.

### Homebrew

Homebrew core and cask have no blood-tui formula, and this repository has no tap, so `brew install blood-tui` and
`brew upgrade blood-tui` are not install paths. If the running binary is already a Homebrew keg, `--upgrade` refuses and
prints `brew upgrade blood-tui`.

### Nix

`nix profile upgrade blood-tui` for a profile. In a flake of your own, `nix flake update blood-tui`, or whatever you named
the input.

### cargo

Reinstall with cargo the way blood-tui was installed: build from source as the README shows
(`cargo build --release -p blood-tui`) and replace the binary under `$CARGO_HOME/bin` (`~/.cargo/bin` by default).

### Dev build

A binary under `target/` is a build artifact, not an install: rebuild it (`cargo build --release -p blood-tui`) and run
the new binary.

### Update check

On startup blood-tui asks GitHub what the latest release is — one `HEAD` request to `releases/latest`, bounded to five
seconds and fully asynchronous. When a newer release exists a toast says `blood-tui vX.Y.Z — ctrl+b u or click
↑vX.Y.Z`. The answer is cached in `$XDG_STATE_HOME/blood-tui/update-check.json` (`~/.local/state/blood-tui/` when XDG is
unset) for 24 hours, so at most one real request happens per day; a cached "newer" answer still shows the toast. Any
network or parse failure stays silent — no toast, no warning.

Opt out either way:

- `update.version_check = false` in your Herdr config, or
- `BLOOD_TUI_NO_UPDATE_CHECK=1` in the environment.

## Uninstall

```sh
rm ~/.local/bin/blood-tui
```

blood-tui leaves little else behind:

- If you changed the theme, status indicators, sound or toast delivery in Settings, those are saved in your Herdr
  config. Other content in that file isn't touched.
- The SSH control socket lives in `$XDG_RUNTIME_DIR/blood-tui-ssh`, or `/tmp/blood-tui-ssh-<uid>`. It expires by itself, and
  you can delete the directory.
- The update-check cache is one JSON file in `$XDG_STATE_HOME/blood-tui/` (`~/.local/state/blood-tui/` when XDG is unset).
- The `blood-tui` layout document is stored on the core.

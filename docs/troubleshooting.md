# Troubleshooting

Common messages and what usually causes them. Messages are quoted exactly as blood-tui prints them.

## Installing

| Message | Cause and fix |
|---|---|
| `install.sh: no prebuilt blood-tui for FreeBSD/amd64` | There's no build for your platform. Build from source. |
| `install.sh: checksum mismatch for blood-tui-… — nothing was installed` | The download didn't match `sha256sums.txt`. Try again. If it keeps happening, don't use the file, and open an issue. |
| `install.sh: blood-tui-… is not listed in sha256sums.txt` | The release has no archive for your platform, or `BLOOD_TUI_VERSION` or `BLOOD_TUI_BASE_URL` is wrong. |
| `install.sh: could not determine the latest release tag` | You're offline, or there's no release yet. Set `BLOOD_TUI_VERSION=v…` to pick one. |
| `install.sh: download failed — does release v… contain …` | The tag or the archive doesn't exist. Check the version. |
| `install.sh: no sha256 tool found` | Install `sha256sum`, `shasum` or `openssl`. |
| `note: <dir> is not on your PATH` | Add it, for example `export PATH="$HOME/.local/bin:$PATH"`, or run `blood-tui` by its full path. |

## Starting

blood-tui starts a core itself when the session is local and nothing answers on its socket: the socket file is
missing, or a stale one refuses the connection. It runs `bc server start` once and the usual reconnect picks the
core up. It never starts a core for `--remote`, and never when `BC_SOCKET` is set: a set `BC_SOCKET` names a
specific core that you manage yourself.

| Message or state | Cause and fix |
|---|---|
| `error: terminal setup: No such device or address (os error 6)` | blood-tui has no terminal: it was piped, run from cron, or started over `ssh` without `-t`. |
| `error: unexpected argument '…'` or `--session needs a value` | A typo on the command line. `blood-tui --help` lists the options. |
| `error: endpoint: session name "…" can't be a folder name` | `--session` and `BC_SESSION` can't contain a path separator. |
| `bc isn't installed` / `install it: curl -fsSL https://raw.githubusercontent.com/Walkercito/blood-core/main/install.sh \| sh` | The socket answers nothing and there's no `bc` on `PATH`. Run the command the notice shows. |
| `Core start failed` / `<first error line>` | `bc server start` ran but failed. The notice shows the first line of its output; run `bc server start` in a shell to see the rest. |
| The sidebar loads but machines show offline or `◐ reconnecting` | No core is answering on the socket yet. If blood-tui started a core it appears on its own. For `--remote` or a set `BC_SOCKET`, start or fix that core yourself: `bc server status`, `bc server start`. |

## Remote

| Message or state | Cause and fix |
|---|---|
| `ssh to host-a exited with exit status …: … command not found` | `bc` isn't on the remote's non-interactive `PATH`. Check with `ssh host-a bc -V`. |
| `ssh to host-a exited with exit status 255` | SSH itself failed: the host is unreachable, the key was rejected, or it needs a prompt, and blood-tui turns prompts off. Get `ssh host-a` working in a normal shell first. |
| `cannot run ssh: …` | There's no `ssh` on this machine's `PATH`. |
| `docker exec on dev-box exited with exit status …` | The container isn't running, the Docker daemon/context is unreachable, or `bc` isn't on the container's default `PATH` (check with `docker exec -i dev-box bc -V`; start a core inside the container with `bc server start`). |
| `ssh+docker on alice@host-a:2222/dev-box exited with exit status …` | SSH failed (`255`), remote `docker` isn't on the remote host's non-interactive `PATH`, the remote container isn't running, or `bc` isn't on the container's default `PATH`. Check with `ssh [-p <port>] [ssh_user@]<ssh_host> docker exec -i [-u <container_user>] <container> bc -V` and ensure the remote login shell is POSIX-compatible when using special characters in `--session`. |
| `cannot run docker: …` | There's no `docker` CLI on this machine's `PATH`. |
| `Core changed — restart blood-tui` / `remote core identity changed (expected …, got …); restart blood-tui to connect to it` | For an `ssh+docker://` endpoint, a subsequent stream or reconnect answered with a different `hello.core.id` than the first handshake (for example after recreating the container with fresh state or switching the remote Docker context). `blood-tui` fails closed before issuing post-`hello` RPCs, halts reconnects and background RPC workers, discards pending input, and degrades the primary endpoint to `! attention`; bounded 3-second transient error notices may briefly appear before returning to the persistent restart banner. Displayed scrollback inspection and `Ctrl+B q` detach remain available until you restart `blood-tui` to connect to the new core. |
| `error: endpoint: bad ssh target …`, `bad docker target …`, or `bad ssh+docker target …` | For SSH, targets can't start with `-` or contain spaces or control characters. For Docker, use `docker://[user@]<container>` with valid container (`[a-zA-Z0-9][a-zA-Z0-9_.-]*`) and user (`[a-zA-Z0-9_][a-zA-Z0-9_.-]*[:...]`) names. For `ssh+docker://`, use `ssh+docker://[ssh_user@]ssh_host[:port]/[container_user@]<container>` with strict ASCII allowlists, valid IPv4 or quoted bracketed IPv6 (`[::1]`, no `%` zone IDs), port `1..=65535` with no leading zeros, and no percent-encoding. |
| Every connection logs in separately | blood-tui couldn't create a private directory for its control socket (see [Remote use](remote.md)). Everything still works, but it's slower. |

## Inside the UI

- **`blood-tui is already running inside bc terminal …; nesting is blocked`.** You started `blood-tui` in a terminal that
  the core it would connect to runs. The inner client would draw its own pane and fight the outer client for that
  terminal's size. Detach first, or open another session or machine (`--session`, `--remote`), which are not
  blocked. To nest on purpose, set `BLOOD_TUI_ALLOW_NESTED=1`. Note: if `blood-tui --remote docker://...` runs inside a
  host `bc` terminal and the container bind-mounts that same host core's Unix socket, `blood-tui` cannot detect the loop
  from `BC_TERMINAL_SOCKET`; detach first (`Ctrl+B q`) or use a separate `--session` inside the container.
- **A nested `blood-tui` is already running and won't quit.** The outer client takes `Ctrl+B` first, so `Ctrl+B q` detaches
  the outer one and leaves the inner one running in its terminal. Close that terminal with `Ctrl+B x`.
- **Copied text doesn't reach the clipboard.** Selection copies through OSC 52, so the terminal you're looking at has
  to allow it. Over SSH that's the terminal on your laptop, not the server. In tmux, use `set -g set-clipboard on`.
- **A program says it copied, but your clipboard didn't change.** Codex, for one, writes the clipboard of the machine
  it runs on when that machine has a display, and sends the copy to your terminal (OSC 52) only when `HERDR_ENV=1`,
  SSH or tmux says something forwards it. Terminals blood-tui creates get `HERDR_ENV=1`. For terminals started another
  way, such as `bc run`, add this line to the shell's startup file (`~/.zshrc` or `~/.bashrc`) on that machine, then
  start a new shell and restart the program:

  ```sh
  [ -n "$BC_TERMINAL_ID" ] && export HERDR_ENV=1
  ```
- **The sidebar has no Git details or agent statuses.** Official `bc` doesn't provide Git details, and agents only show
  a status if they report it through OSC 7501. See [Core compatibility](compatibility.md).
- **A pane shows a size notice.** Another client, such as blood-app, may own that terminal's size. Click the notice to
  take control.
- **`Ctrl+V` says `No image to paste` or `Image paste unavailable` though you copied an image.** The clipboard read
  needs `wl-paste` under Wayland or `xclip` under X11; install whichever your display uses. When both displays are
  reachable (Wayland with XWayland) both tools are tried, so an image only reachable through X11 still pastes.
  `The clipboard owner stopped answering` means a tool hit its deadline — the clipboard owner or the XWayland
  bridge is wedged. Check `wl-paste --list-types` and `xclip -selection clipboard -t TARGETS -o` by hand.
- **Shortcuts do nothing and every key goes to the program.** The keyboard lock is on. Press the key the `LOCKED` bar
  names, `Ctrl+G` by default, to turn it off.
  The tab bar shows when it's on.
- **On macOS, `Ctrl+B q` doesn't exit.** Known issue. Automated tests on macOS see blood-tui keep running after this key
  in a pseudo-terminal. The cause isn't known yet, and it hasn't been checked in a real macOS terminal. If you hit it,
  close the terminal window: your agents keep running in the core. Please open an issue with your macOS version and
  terminal.

## Reporting a bug

Include the output of `blood-tui --version`, your OS and terminal, and the exact message or a screenshot.

# Core compatibility

`blood-tui` speaks protocol generation 1 to [blood-core](https://github.com/Walkercito/blood-core) (`bc`).
It reads optional capabilities from each core's `hello.result.features`. When a capability is missing, the affected
part of the UI stays blank or uses a fallback; it does not error or loop.

| Feature | In `blood-core` | In `blood-tui` |
|---|---|---|
| Protocol generation 1 (plain and framed) | yes | required |
| `size_control`, `automatic_input`, `resize_notifications` | negotiated from `hello` | ordered sizes when present; existing resize path otherwise |
| `put_chunks` | optional | chunked image paste when advertised, one `terminal.put` otherwise |
| `repository_facts` | optional | Git branch and worktree grouping probe through `machine.exec` when absent |
| `os_hostname` | optional | local hostname fallback when absent |
| `quiet_human_release` | optional | flag sent only when advertised |
| Agent status (OSC 7501) | yes | rendered from core status; the TUI never scrapes panes |
| `doc.get` / `doc.set` | yes | `blood-tui` and `blood-tui-focus` documents; optional `blood-app` document is read-only unless registration is enabled |

Unknown fields and event kinds are ignored. Optional fields stay absent.

## Test coverage

- `crates/blood-proto/tests/` covers endpoint discovery, protocol codecs, fake cores, and optional features.
- `crates/blood-tui/tests/` covers the PTY UI, input, paste, waiting, and scratch-core flows.
- Real-core tests are opt-in through `BLOOD_TUI_TEST_CORE`; ordinary `cargo test` never touches a real session.

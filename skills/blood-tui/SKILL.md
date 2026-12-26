---
name: blood-tui
description: "Use when working in blood-tui and the user asks to open another agent with a specific CLI or model in a new tab in the same workspace, start a discussion or development session, arrange agents as panes or worker popups, place worktrees, locate a bc terminal, or change blood-tui config or keys."
---

# blood-tui: how the person sees your terminals

blood-tui is a terminal client for `bc`. It renders what `bc` runs and has no
control CLI for agents. Read `bc --skill` before running any `bc` command:
the installed `bc` binary is the authority for commands, flags, templates,
messaging, waits, and recovery; this manual covers only how blood-tui arranges,
names, and displays terminals. The desktop window has its own manual
the desktop app has its own manual. Your address is `$BC_TERMINAL_ID`. `blood-tui --skill`
prints the copy that matches the installed binary.

A *space* (workspace) groups terminals under one workspace identity. A *tab*
is one `blood.tab` identity inside that space. Multiple terminals sharing the
same space and tab appear as *panes* side by side.

## Safe commands

Inspect with `bc ls` and `bc get <t>`. From `blood-tui`, run only `--version`,
`--help`, and `--skill`. Bare `blood-tui` takes over the terminal and waits for a
person; inside a bc terminal it stops with `nesting is blocked`. Never stop,
restart, or upgrade the person's `bc` core or `blood-tui` unless asked.

## Choose where the agent appears

Match the layout to what the person asked for:

| Person's intent | Placement |
|---|---|
| Background helper or quick review ("check this for me") | Default child worker: no `blood.space` label; appears nested under your agent row and opens in a popup, keeping the tab bar clean. |
| New tab in the same workspace ("open a new tab with CLI X / model Y to discuss or develop") | Same workspace identity + a new readable `blood.tab=<name>` (see below). |
| Side by side in the current tab ("put it beside me") | Same workspace identity + the caller's existing `blood.tab` value (auto-split; exact split direction and ratio are layout-managed). |

## Open an agent in the same workspace

First inspect your own terminal to learn its exact workspace identity and
working directory:

```sh
bc get --json "$BC_TERMINAL_ID"
```

blood-tui resolves workspace membership in this order:

1. The read-only `blood-app` document, if present.
2. Worker hiding: a live child with a `parent` and no `blood.space` label gets
   no tab and attaches to its parent's space as a popup worker.
3. The `blood.space` label.
4. Repository checkout identity (on cores with `repository_facts`), else
   machine plus launch `cwd` (displayed as the folder's basename).

### When the caller has a `blood.space` label (primary path)

Copy the caller's `blood.space` value **verbatim** — whether it is a readable
name (`team`), a 32-hex opaque id, or a `blood-app` `sp…` id — and pick a new,
unused readable `blood.tab=<tab>` name:

```sh
bc run --bg --json --name "$name" --cwd "$cwd" \
  --label "blood.space=$space" \
  --label "blood.tab=$tab" \
  --outlive-parent <template-or-cli> "<task>"
```

- Never replace a 32-hex or `sp…` `blood.space` id with a folder basename, or
  blood-tui will create a second space with the same display name.
- Even when a space comes from `blood-app`, a live terminal carrying the same
  `blood.space` id joins that space in blood-tui (though `bc run` does not write
  to `blood-app`'s desktop document, and an explicit `blood-app` placement
  overrides a conflicting label).
- Leaving `blood.tab` unset is a distinct identity from `blood.tab=default`.
  Readable `blood.tab` values become the tab title unless the person renamed
  the tab; 32-hex and `tb`+32-hex values are opaque identities.

### When the caller has no `blood.space` label (fallback space)

Do **not** assume an unlabeled caller is a plain folder space: it may be placed
by `blood-app` or be a hidden worker itself. For a true fallback space:

- Setting only `blood.tab` does **not** bypass worker hiding (`blood.space` is
  what opts out of worker hiding).
- Setting `blood.space` only on the child splits it into a second space.
- Do **not** relabel the caller with `bc label`: native space promotion
  migrates all members and saved layout atomically via CAS, which manual
  labels cannot reproduce.

To open a separate tab in the same fallback space safely, start it with
`--no-parent` and the exact same launch `cwd` (or checkout) reported in
`bc get --json`:

```sh
bc run --bg --json --no-parent --name "$name" \
  --cwd "$cwd" --label "blood.tab=$tab" \
  <template-or-cli> "<task>"
```

Prefer the caller's JSON `cwd` (or repository root) over an arbitrary shell
`$PWD`, then wait and communicate by the returned terminal address instead of
`bc wait --children`. If you need parent-child tracking instead, start a
default hidden worker and let the person click `↗ keep` in its popup.

### Across machines

Workspace identity is scoped per machine: identical labels or paths on two
machines never merge. When running from another core against a remote machine,
pass `--on "$machine"` with an absolute path on that machine, copy labels from
a terminal on that machine, and keep the returned `machine/tN` address for all
later commands.

## Lifetime and handoff

| Launch flags | Survives caller exit | `bc wait --children` | blood-tui display |
|---|---|---|---|
| Default (`--parent` implicit, no `blood.space`) | No | Yes | Nested worker row + popup |
| Default + `blood.space` | No | Yes | Normal tab or pane |
| Default + `blood.space` + `--outlive-parent` | Yes | Yes | Normal tab or pane |
| `--no-parent` | Yes | No | Normal fallback tab or pane |

blood-tui nests agent rows only for hidden popup workers; a child with
`blood.space` stays a normal top-level tab while still participating in core
`bc wait --children`. Use `--outlive-parent` when opening a tab the person may
keep using after you finish; omit it for disposable helpers you clean up
yourself. (`--keep` recovers a dead program into a shell and is independent of
parent lifetime.)

## Discuss or develop with another agent

Follow `bc --skill` for exact command flags and recovery; keep this contract
for multi-turn work in blood-tui:

1. **Choose the agent:** check `bc templates` first and use a template only if
   its CLI and model match what the person asked for; otherwise launch the
   requested CLI directly in interactive mode (never one-shot print modes).
2. **Launch cleanly:** always pass `--bg`, a unique `--name`, exact `--cwd`,
   clear scope (read-only for discussion/review; explicit file boundaries for
   development), and your own `$BC_TERMINAL_ID` if it should report back.
3. **Verify readiness:** check `first_message.sent` on template launches, or
   wait until ready (`bc wait <t>`, `bc get <t>`, `bc read <t>`) before sending
   a prompt so startup sign-in checks or trust dialogs do not drop it.
4. **Drive turns:** reuse the same terminal with `bc send --wait <t>` followed
   by `bc read --lines <n> <t>`. On timeout or uncertain delivery, read before
   retrying; for long reports, ask the peer to write a file and reply with its
   path.
5. **Hand off `blocked` to the person:** if the peer enters `blocked` (approval
   or question) or `error`, inspect `bc read <t>` and report it to the person.
   Sidebar visibility does not replace telling the person; never bypass
   approvals with `--force` unless explicitly instructed.
6. **Finish cleanly:** kill and remove temporary helpers after acceptance;
   leave user-requested tabs alive and report their machine, address, tab name,
   and current status.

`bc get` confirms terminal labels and state, not final UI layout (which also
depends on `blood-app` and saved layout documents).

## Focus and layout ownership

Layout belongs to the person: never edit the `blood-tui` or `blood-app` documents
directly, and change placement only through labels (`blood.title=<text>` sets
the pane title; `blood.seen=<n>` is written by blood-tui only).

Do **not** move the person's focus unless they explicitly asked to switch to a
terminal. External focus requests use the connected core's `blood-tui-focus`
document (`docs/layout.md`): each request needs a fresh `id`, applies to every
connected blood-tui viewer, and is dropped while locked or covered by an overlay.
Prefer targeting an exact terminal address.

## Give each agent a worktree

`bc` has no worktree commands. `bc exec` runs git, and `bc run --cwd` starts
the agent in the checkout. Use one space per task, named after it, and each
worktree nests under its repository with its branch:

```sh
bc exec git -C /path/to/app worktree add -b task-a /home/user/.blood-tui/worktrees/app/task-a
bc run --bg --name task-a --cwd /home/user/.blood-tui/worktrees/app/task-a \
  --label blood.space=task-a --label blood.tab=main <agent> "<task>"
```

Put the checkout where `Ctrl+B G` puts it: `<root>/<repo>/<slug>`.
- `<root>` is `[worktrees] directory` in the Herdr config, default
  `~/.blood-tui/worktrees`.
- `<repo>` is the repository's folder name.
- `<slug>` is the branch lowercased, each run of other characters becoming one
  `-` (`worktree/Fix Bug` is `worktree-fix-bug`).

`blood-app` keeps case, `.` and `_` in that name. Name branches with lowercase
letters, digits, `-` and `/`, and both clients pick the same path.

Pass an absolute path inside the home of the machine that holds the checkout.
`bc exec` runs no shell, so a `~` from the config stays literal and git
creates a folder named `~`. Keep the checkout outside the repository.
Confirm with `git worktree list` and `bc get task-a`.

After the person accepts the work, stop and remove the agents' terminals as
`bc --skill` describes. Then run `git worktree remove <path>` and
`git branch -d <branch>`. Git refuses a dirty checkout and an unmerged branch;
ask the person before forcing either. A done agent stays in the sidebar until
you kill and remove it.

## Change the config

blood-tui reads the Herdr config: `~/.config/blood-tui/config.toml`, or the file in
`$BLOOD_TUI_CONFIG_PATH`. Edit only the asked setting, then tell the person to
press `Ctrl+B Shift+R`. A broken section keeps its old value and the client
reports it. `blood-tui --help` lists the default keys; `Ctrl+B ?` shows the
person's own.

A custom command bound in that config runs with `HERDR_ENV=1` and describes
the focused terminal in `BLOOD_TUI_FOCUSED_TERMINAL`, `BLOOD_TUI_FOCUSED_MACHINE`,
`BLOOD_TUI_FOCUSED_SPACE`, and `BLOOD_TUI_FOCUSED_TAB`. Pass them to `bc` as addresses.

# blood-tui

A terminal UI for [blood-core](https://github.com/Walkercito/blood-core) (`bc`), with a sidebar, tabs and split panes
for your terminals and agents, locally or over SSH. A fork of `hc-tui`; not affiliated with the Herdr project.

You need `bc` installed and running. Put `blood-tui` on your PATH and run it:

```sh
blood-tui                    # the session in $BC_SESSION, or "default"
blood-tui --session work
blood-tui --remote host-a    # over SSH
```

Check this archive against `sha256sums.txt` from the same release before installing it.

Docs and issues: <https://github.com/Walkercito/blood-tui>. Licensed under the Apache License 2.0 (see `LICENSE` and
`NOTICE`).

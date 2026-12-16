# The last command is kept in the mock-sso folder

## Context

A tunnel address is long and changes rarely: a person behind a tunnel types the same
`--tunnel https://sso.example.com` on every start, often from another folder or shell.

## Decision

**Every start writes its options to `~/.mock-sso/last-command.json`. A start without options
starts with them again. Options replace them all; `--tunnel ""` is the way to start with none.**

- The options are written in full: the tunnel address with its scheme, the port when it is not the
  default, the `--users` file as an absolute path, so it works from any folder, and `--lock`.
- Options are not merged with the saved ones: what is typed is what runs, and is saved. `--tunnel
  ""` means no tunnel, so `mock-sso --tunnel ""` starts on port 9090 with nothing else and saves
  that.
- A start with the saved options prints them, and how to replace them.
- Tests, the xtask and scripts always pass `--port`, so they never pick up a person's options.
- `--agent` is not an option that is kept: it is never written, and it does not count as an option
  when the saved ones are picked, so `mock-sso --agent` starts agent mode with the saved options
  (see [agent-mode-answers-without-the-login-page](agent-mode-answers-without-the-login-page.md)).

## Consequences

- A plain `mock-sso` can reopen a tunnel. It prints the options it used and the tunnel warning, as
  any tunnel start does.
- One file for every port: the last start wins, whichever port it used.

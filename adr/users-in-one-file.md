# Users in one file

## Context

Several mock-sso instances can run at once, on different ports, for different projects. Each
project has its own test users. A user is plain data: an email, a name, a subject and attributes.

The users once lived in the localStorage of the browser. A private window forgets them when it
closes, and every tunnel address is a new origin with an empty list, so a person behind a tunnel
added the same user again and again. Seeding a browser list from files, once per email, made the
list depend on what each browser had seen before.

## Decision

**The users of the login page live in one file: the `--users <file>` given, else
`~/.mock-sso/users/<port>.json`. `--lock` makes the list read only.**

- The file is a JSON array of `{ email, name?, sub?, attributes? }`, written with two spaces of
  indent. `sub` defaults to the email and `name` to the part of the email before `@`.
- The file of the port is written with Jane Doe and John Doe of acme.com when it is missing. A
  `--users` file must exist and be valid, or mock-sso does not start: it is the whole list, with
  no default users.
- `/api/info` and `GET /api/users` give `{ file, locked, users, lastUsed }`, read from the file on
  every call, so a file edited by hand shows on the next page load. The page sends every change
  with `PUT /api/users` (`{ users }`, the whole list); the server checks that each one is a user.
- `--lock`: `PUT /api/users` answers 403, and the page has no add, edit or remove controls.
- The user of the last sign-in (`lastUsed`, an email) is kept in memory and listed first, so a
  sign-in never writes the file, also when it is locked. The others follow the order of the file.
- The login page still sends the picked user with the sign-in: the file is not read to sign in.
  Agent mode, `mock-sso user <email>` and the password grant read it for the user of an email.

## Consequences

- A private window, another browser, a tunnel URL and a restart all see the same list.
- A project keeps its users in its repository with `--users`; edits on the page change that file,
  unless `--lock` keeps it as written.
- Anyone who reaches a tunnel can change an unlocked list, as they can already sign in as anyone.
- Two tabs that edit at once: the last change wins, the whole list.

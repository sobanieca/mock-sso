# Users in a file of the port

## Context

Several mock-sso instances can run at once, on different ports, for different projects. Each
project has its own test users. A user is plain data: an email, a name, a subject and attributes.

The users first lived in the localStorage of the browser. A private window forgets them when it
closes, and every tunnel address is a new origin with an empty list, so a person behind a tunnel
added the same user again and again.

## Decision

**The server keeps the users of the login page in `~/.mock-sso/users/<port>.json`. With a
`--users` file, it keeps none: the users live in the localStorage of the browser.**

- One file per port: `localhost:<port>` and the tunnel to that port share a list, other instances
  do not.
- `/api/info` hands the saved list to the page (`savedUsers`, `null` with `--users`); the page
  sends every change with `PUT /api/users`, the whole list. The file holds the objects of the page
  as they are (`{ users, seededEmails }`); the server checks only that each user has an email.
- The login page still sends the picked user with the sign-in: the file is never read to sign in.
- The last used user is marked and listed first.
- `--users <file>` and `--user <email>` seed users: the page adds each seeded email once. A seeded
  user the person removed is not added again.
- The Users page copies and downloads the list as a `--users` file.

## Consequences

- A private window, another browser, a tunnel URL and a restart all see the same list.
- A `--users` file keeps a project's list in the project: those users are not saved, so the file
  stays the source.
- Anyone who reaches a tunnel can change the list, as they can already sign in as anyone.
- Two tabs that edit at once: the last change wins, the whole list.

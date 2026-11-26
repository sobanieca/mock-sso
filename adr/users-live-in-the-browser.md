# Users live in the browser

## Context

Several mock-sso instances can run at once, on different ports, for different projects. Each
project has its own test users. A user is plain data: an email, a name, a subject and attributes.

## Decision

**The users of the login page live in the localStorage of the browser. The server keeps no user
list: the login page sends the picked user with the sign-in.**

- localStorage is per origin, so each port and each tunnel URL has its own list.
- The last used user is marked and listed first.
- `--users <file>` and `--user <email>` seed users: `/api/info` hands them to the page, which adds
  each seeded email once. A seeded user the person removed is not added again.
- The Users page copies the list as a `--users` file.

## Consequences

- Nothing to migrate or store on the server, and instances do not share users by accident.
- A new browser, or a tunnel URL, starts empty: seed files share a list.

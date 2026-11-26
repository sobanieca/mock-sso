# The login page works from the keyboard

## Context

Testing a sign-in means signing in many times a day. The login page should take one key.

## Decision

**The users are a listbox that has the focus when the page opens.**

- `↑` `↓` (and `j` `k`) move, `Enter` signs in, `1`-`9` sign in as that user, `E` edits, `N` adds a
  user, `X` returns an error of the person's choice, `R` turns editing of the response on or off,
  `Esc` cancels the sign-in. A hint line under the card lists the keys.
- The last used user is first and selected.
- The page has nothing else: the app it signs in to, the protocol, the users, the checkbox that
  edits the response, New user, Error and Cancel.

## Consequences

- The picker is a component of its own (`ui/src/login/user-picker.js`): the standard list of imp
  has no active row.

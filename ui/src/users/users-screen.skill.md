# usersScreen - the screen at `/users`: the users of the login page, to add, edit, remove and copy as a seed file

```js
usersScreen()
```

Takes no props. Reads and writes `mocksso.users`, and reads `mocksso.info` to say where the list
lives: the users file of the server, or this browser when mock-sso was started with `--users`. The list is sorted with the last used user first,
tagged "Last used". "Copy as JSON" copies the list in the format of `mock-sso --users <file>`; it is left out on a plain http origin, where the browser has no clipboard. "Download" saves the same list as `mock-sso-users.json`, on any origin.
Edits open `userDialog`.

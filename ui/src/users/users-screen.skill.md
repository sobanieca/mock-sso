# usersScreen - the screen at `/users`: the users of the login page, to add, edit, remove and copy as a users file

```js
usersScreen()
```

Takes no props. Reads and writes `mocksso.users`, and reads `users` of `mocksso.info` to say which
file mock-sso keeps the list in. The user of the last sign-in comes first, tagged "Last used", then
the others in the order of the file. "Copy as JSON" copies the list in the format of the users file
(`mock-sso --users <file>`); it is left out on a plain http origin, where the browser has no
clipboard. "Download" saves the same list as `mock-sso-users.json`, on any origin. Edits open
`userDialog`. When mock-sso runs with `--lock` (`users.locked`), there is no Add user button and
the rows have no edit or remove buttons.

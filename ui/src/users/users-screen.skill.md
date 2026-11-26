# usersScreen - the screen at `/users`: the users of this browser, to add, edit, remove and copy as a seed file

```js
usersScreen()
```

Takes no props. Reads and writes `mocksso.users`. The list is sorted with the last used user first,
tagged "Last used". "Copy as JSON" copies the list in the format of `mock-sso --users <file>`.
Edits open `userDialog`.

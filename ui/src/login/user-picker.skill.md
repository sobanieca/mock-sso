# userPicker - the users as a keyboard-first listbox: click or Enter signs in

```js
userPicker({
  users, // state of the sorted users
  active, // writable state of the active user id
  lastUsedId, // id tagged "Last used"
  onPick,
  onEdit, // null: E does nothing (--lock)
  onNew, // null: N does nothing (--lock)
  onCancel,
  onError,
  onToggleEditResponse,
})
```

| Key          | Does                          |
| ------------ | ----------------------------- |
| ↑ ↓, j k     | move the active user          |
| Home, End    | first, last user              |
| Enter, Space | sign in as the active user    |
| 1-9          | sign in as that user          |
| E            | `onEdit(active user)`, if set |
| N            | `onNew()`, if set             |
| X            | `onError()`                   |
| R            | `onToggleEditResponse()`      |
| Esc          | `onCancel()`                  |

The listbox takes the focus on mount, and `aria-activedescendant` follows the active user; the
host forwards `focus()` to it. Hovering a row makes it active. Rows show an avatar, the name, the
email and the number key.

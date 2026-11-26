# userDialog - the modal that adds or edits a user: email, name, subject and attributes

```js
const open = initState(self, 'myscreen.dialogOpen', false)
const editing = initState(self, 'myscreen.editing', null)
userDialog({ open, editing, onSave: (user) => users.set((all) => saveUser(all, user)) })

editing.set(emptyUser()) // or an existing user
open.set(true)
```

| Prop      | Values                 | Notes                                                    |
| --------- | ---------------------- | -------------------------------------------------------- |
| `open`    | writable boolean state | the dialog writes `false` back when the person closes it |
| `editing` | state of a user        | read when the dialog opens; set it before `open`         |
| `onSave`  | `(user) => void`       | the edited user, with the same `id`                      |

The email field takes the focus on open. Attributes are rows of name and value
(`mock-sso-attribute-rows`); a value that is a JSON array or object stays JSON when it is sent.
Set `editing` before `open`: the form is built from it on each open.

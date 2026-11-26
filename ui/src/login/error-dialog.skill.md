# errorDialog - the modal that picks the error the app receives instead of a user

```js
const open = initState(self, 'myscreen.errorOpen', false)
errorDialog({ open, protocol: 'oidc', onSubmit: (error) => finish({ error }) })
```

| Prop       | Values                      | Notes                                         |
| ---------- | --------------------------- | --------------------------------------------- |
| `open`     | writable boolean state      | the dialog writes `false` back when it closes |
| `protocol` | `'oidc'` or `'saml'`        | picks the suggested codes and the wording     |
| `onSubmit` | `async ({ code, message })` | the dialog closes when the promise resolves   |

The code is a `comboBox` with the common OAuth error codes or SAML statuses, and takes any
printable text. The message is optional. The code field takes the focus on open.

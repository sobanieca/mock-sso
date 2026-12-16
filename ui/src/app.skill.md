# root - the app frame: shell, router, the API client and the app-wide states

```js
import { root } from './app.js'

mount('#app', root())
```

Takes no props. It owns everything app-wide:

| Name            | Kind        | Holds                                                                 |
| --------------- | ----------- | --------------------------------------------------------------------- |
| `mocksso.api`   | http client | the server API, same origin as the page                               |
| `mocksso.users` | state       | the users of the login page                                           |
| `mocksso.info`  | state       | `/api/info`: the endpoints, the certificate, the users file (`users`) |

The `mock-sso-user-list` child loads `/api/info`, owns the users state and renders the router once
it is known, so every screen starts with the list. The server keeps the list in one file: the
`--users` file, else `~/.mock-sso/users/<port>.json`. `users` of `/api/info` is
`{ file, locked, users, lastUsed }`: the users as the file has them, and the email of the user of
the last sign-in. Every change of the state is sent with `PUT /api/users` (`src/lib/saved-users.js`:
one call at a time, the latest list, nothing when it did not change), unless `locked` (`--lock`).

The setup screen binds the root; `src/locales/en.js` names it "Setup". The login node is the
`signIn` node of the shell, so it renders without the chrome.

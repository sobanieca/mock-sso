# root - the app frame: shell, router, the API client and the app-wide states

```js
import { root } from './app.js'

mount('#app', root())
```

Takes no props. It owns everything app-wide:

| Name                   | Kind        | Holds                                                         |
| ---------------------- | ----------- | ------------------------------------------------------------- |
| `mocksso.api`          | http client | the server API, same origin as the page                       |
| `mocksso.users`        | state       | the users of the login page                                   |
| `mocksso.seededEmails` | state       | emails of seeded users already added once                     |
| `mocksso.info`         | state       | `/api/info`: the endpoints, the certificate, the seeded users |

The `mock-sso-user-list` child loads `/api/info`, owns the two user states and renders the router
once they are known, so every screen starts with the list. Where the list lives:

- `savedUsers` of `/api/info` is set (no `--users` file): the server keeps the list in a file of
  its port. The states start from it, and every change is sent with `PUT /api/users`
  (`src/lib/saved-users.js`: one call at a time, the latest list, nothing when it did not change).
- `savedUsers` is `null` (a `--users` file): the states persist in localStorage, so every origin
  (each port, each tunnel) has its own list.

Each seeded user is added once: a seeded user that the person removed is not added again. The
setup screen binds the root; `src/locales/en.js` names it "Setup". The login node is the `signIn`
node of the shell, so it renders without the chrome.

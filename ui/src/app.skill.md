# root - the app frame: shell, router, the API client and the app-wide states

```js
import { root } from './app.js'

mount('#app', root())
```

Takes no props. It owns everything app-wide:

| Name                   | Kind        | Holds                                                         |
| ---------------------- | ----------- | ------------------------------------------------------------- |
| `mocksso.api`          | http client | the server API, same origin as the page                       |
| `mocksso.users`        | state       | the users of the login page, persisted in localStorage        |
| `mocksso.seededEmails` | state       | emails of seeded users already added once, persisted          |
| `mocksso.info`         | state       | `/api/info`: the endpoints, the certificate, the seeded users |

The users live in localStorage, so every origin (each port, each tunnel) has its own list. The
`mock-sso-seeder` child loads `/api/info` and adds each seeded user once: a seeded user that the
person removed is not added again. The setup screen binds the root; `src/locales/en.js` names it
"Setup". The login node is the `signIn` node of the shell, so it renders without the chrome.

import { component } from 'imp'
import { initHttpClient, useHttpClient } from 'imp/http'
import { luFlaskConical, luPlug, luUsers } from 'imp/icons'
import { router } from 'imp/router'
import { initState, useState } from 'imp/state'
import { heading, link, text } from 'imp/std'
import { loader, toast } from 'imp/std/feedback'
import { stack } from 'imp/std/layout'
import { appLogo, shell, themeSelect } from 'imp/std/shell'
import { app } from './app-map.js'
import { savedUsers } from './lib/saved-users.js'
import { fromFile, toPayload } from './lib/users.js'
import { loginScreen } from './login/login-screen.js'
import { errorScreen } from './pages/error-screen.js'
import { signedOutScreen } from './pages/signed-out-screen.js'
import { playgroundScreen } from './playground/playground-screen.js'
import { setupScreen } from './setup/setup-screen.js'
import { usersScreen } from './users/users-screen.js'

// The users of the login page, and the screens that use them. The server
// keeps the list in one file (`users` of /api/info); every change is sent
// with PUT /api/users, unless mock-sso was started with --lock.
const userList = component('mock-sso-user-list', {
  loading: () => loader({ label: 'Loading' }),
  setup: async (self) => {
    const api = useHttpClient(self, 'mocksso.api')
    const loaded = await api.get('/api/info')
    useState(self, 'mocksso.info').set(loaded)
    const users = initState(self, 'mocksso.users', loaded.users.users.map(fromFile))
    if (!loaded.users.locked) {
      const list = () => ({ users: users.get().map(toPayload) })
      const save = savedUsers(api, list())
      users.watch(self, () => save(list()))
    }
    return screens()
  },
})

const screens = () =>
  router({
    map: app,
    screens: {
      [app]: () => setupScreen(),
      [app.users]: () => usersScreen(),
      [app.playground]: ({ query }) => playgroundScreen(query),
      [app.login]: ({ query }) => loginScreen(query.request),
      [app.error]: ({ query }) => errorScreen(query.message),
      [app.signedOut]: () => signedOutScreen(),
    },
    title: ({ crumbs }) => (crumbs.length > 1 ? `${crumbs.at(-1)} - mock-sso` : 'mock-sso'),
    notFound: () =>
      stack(
        { gap: 2 },
        heading('Page not found'),
        text(link({ href: app.href() }, 'Back to the setup')),
      ),
  })

export const root = component('mock-sso-root', {
  styles: ':host { --imp-shell-bare-inline-size: 60rem; }',
  setup: (self) => {
    initHttpClient(self, 'mocksso.api', {
      headers: { accept: 'application/json' },
      requestId: false,
    })
    initState(self, 'mocksso.info')
    return shell(
      {
        map: app,
        logo: appLogo({ label: 'mock-sso' }),
        nav: {
          [app]: { icon: luPlug },
          [app.users]: { icon: luUsers },
          [app.playground]: { icon: luFlaskConical },
          [app.login]: { hidden: true },
          [app.error]: { hidden: true },
          [app.signedOut]: { hidden: true },
        },
        navbarExtras: [themeSelect()],
        signIn: app.login,
      },
      toast({ client: 'mocksso.api', message: (error) => error.body?.message ?? error.message }),
      userList(),
    )
  },
})

import { component } from 'imp'
import { initHttpClient, useHttpClient } from 'imp/http'
import { luFlaskConical, luPlug, luUsers } from 'imp/icons'
import { router } from 'imp/router'
import { initState, useState } from 'imp/state'
import { heading, link, text } from 'imp/std'
import { toast } from 'imp/std/feedback'
import { stack } from 'imp/std/layout'
import { appLogo, shell, themeSelect } from 'imp/std/shell'
import { app } from './app-map.js'
import { mergeSeeds } from './lib/users.js'
import { loginScreen } from './login/login-screen.js'
import { errorScreen } from './pages/error-screen.js'
import { signedOutScreen } from './pages/signed-out-screen.js'
import { playgroundScreen } from './playground/playground-screen.js'
import { setupScreen } from './setup/setup-screen.js'
import { usersScreen } from './users/users-screen.js'

// Loads the server info once, and adds the users seeded with --users and
// --user to the list of this browser.
const seeder = component('mock-sso-seeder', {
  setup: async (self) => {
    const users = useState(self, 'mocksso.users')
    const seen = useState(self, 'mocksso.seededEmails')
    const info = useState(self, 'mocksso.info')
    const loaded = await useHttpClient(self, 'mocksso.api').get('/api/info')
    info.set(loaded)
    const merged = mergeSeeds(users.get(), seen.get(), loaded.seedUsers)
    users.set(merged.users)
    seen.set(merged.seen)
    return null
  },
})

export const root = component('mock-sso-root', {
  styles: ':host { --imp-shell-bare-inline-size: 60rem; }',
  setup: (self) => {
    initHttpClient(self, 'mocksso.api', {
      headers: { accept: 'application/json' },
      requestId: false,
    })
    initState(self, 'mocksso.users', [], { persist: true })
    initState(self, 'mocksso.seededEmails', [], { persist: true })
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
      seeder(),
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
      }),
    )
  },
})

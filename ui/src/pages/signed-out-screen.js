import { component } from 'imp'
import { heading, link, text } from 'imp/std'
import { card } from 'imp/std/display'
import { stack } from 'imp/std/layout'
import { app } from '../app-map.js'

export const signedOutScreen = component('mock-sso-signed-out-screen', {
  styles: ':host { display: block; max-inline-size: 28rem; margin-inline: auto; }',
  setup: () =>
    card(
      stack(
        { gap: 3 },
        heading({ level: 1 }, 'You are signed out'),
        text(
          { tone: 'secondary' },
          'mock-sso keeps no session, so the next sign-in shows the login page again.',
        ),
        text(link({ href: app.href() }, 'Back to the setup')),
      ),
    ),
})

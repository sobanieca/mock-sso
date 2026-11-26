import { component } from 'imp'
import { heading, link, text } from 'imp/std'
import { card } from 'imp/std/display'
import { stack } from 'imp/std/layout'
import { app } from '../app-map.js'

export const errorScreen = component('mock-sso-error-screen', {
  styles: ':host { display: block; max-inline-size: 28rem; margin-inline: auto; }',
  setup: (_self, message) =>
    card(
      stack(
        { gap: 3 },
        heading({ level: 1 }, 'The sign-in could not start'),
        text(message || 'The request of the app is not valid.'),
        text(
          { tone: 'secondary' },
          'Check the settings of your app against the ',
          link({ href: app.href() }, 'setup page'),
          '.',
        ),
      ),
    ),
})

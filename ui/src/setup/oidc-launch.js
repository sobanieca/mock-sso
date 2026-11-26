import { component } from 'imp'
import { initState } from 'imp/state'
import { button } from 'imp/std'
import { form, textField } from 'imp/std/inputs'
import { flex } from 'imp/std/layout'
import { leaveFor } from '../lib/delivery.js'
import { launchUrl } from '../lib/launch.js'

const EMPTY = { initiate_login_uri: '', login_hint: '', target_link_uri: '' }

// Starts a third-party initiated OIDC sign-in: the browser goes to the login
// initiation endpoint of the app with iss, which then sends an authorization
// request. The last values are remembered.
export const oidcLaunch = component('mock-sso-oidc-launch', {
  setup: (self) => {
    const last = initState(self, 'mocksso.launch.oidc', EMPTY, { persist: true })
    return form(
      {
        initialValues: { ...EMPTY, ...last.get() },
        onSubmit: (values) => {
          last.set(values)
          leaveFor(launchUrl('/oidc/initiate-login', values))
        },
      },
      textField({
        field: 'initiate_login_uri',
        label: 'Login initiation URL of the app',
        type: 'url',
        required: true,
        placeholder: 'https://app.example.com/login',
        help: 'The initiate_login_uri: the page of the app that starts a sign-in when it gets iss.',
      }),
      textField({
        field: 'login_hint',
        label: 'Login hint',
        placeholder: 'ada@example.com',
        help: 'The app passes it on, and the login page selects that user.',
      }),
      textField({
        field: 'target_link_uri',
        label: 'Target link URI',
        type: 'url',
        help: 'The page of the app to open after the sign-in.',
      }),
      flex(button({ variant: 'primary', submit: true }, 'Start sign-in')),
    )
  },
})

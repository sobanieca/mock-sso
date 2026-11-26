import { component } from 'imp'
import { initState } from 'imp/state'
import { button } from 'imp/std'
import { form, select, textField } from 'imp/std/inputs'
import { flex } from 'imp/std/layout'
import { leaveFor } from '../lib/delivery.js'
import { launchUrl } from '../lib/launch.js'

const EMPTY = { acs: '', audience: '', relay_state: '', name_id_format: '' }

// Starts an IdP-initiated SAML sign-in: the login page, then a response with
// no InResponseTo posted to the ACS URL. The last values are remembered.
export const samlLaunch = component('mock-sso-saml-launch', {
  setup: (self, { nameIdFormats }) => {
    const last = initState(self, 'mocksso.launch.saml', EMPTY, { persist: true })
    return form(
      {
        initialValues: { ...EMPTY, ...last.get() },
        onSubmit: (values) => {
          last.set(values)
          leaveFor(launchUrl('/saml/idp-initiated', values))
        },
      },
      textField({
        field: 'acs',
        label: 'ACS URL',
        type: 'url',
        required: true,
        placeholder: 'https://app.example.com/saml/acs',
        help: 'Where the response is posted.',
      }),
      textField({
        field: 'audience',
        label: 'Audience (SP entity ID)',
        help: 'The ACS URL when left empty.',
      }),
      textField({
        field: 'relay_state',
        label: 'RelayState',
        help: 'Often the page of the app to open after the sign-in.',
      }),
      select({
        field: 'name_id_format',
        label: 'NameID format',
        options: [
          { value: '', label: 'Email (default)' },
          ...nameIdFormats.map((format) => ({ value: format, label: format.split(':').at(-1) })),
        ],
      }),
      flex(button({ variant: 'primary', submit: true }, 'Start sign-in')),
    )
  },
})

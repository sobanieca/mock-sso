import { component, delay } from 'imp'
import { button } from 'imp/std'
import { comboBox, form, textField } from 'imp/std/inputs'
import { dialog, flex } from 'imp/std/layout'

const OIDC_ERRORS = [
  'access_denied',
  'login_required',
  'consent_required',
  'interaction_required',
  'account_selection_required',
  'invalid_request',
  'invalid_scope',
  'unauthorized_client',
  'server_error',
  'temporarily_unavailable',
]

const SAML_ERRORS = [
  'AuthnFailed',
  'RequestDenied',
  'NoPassive',
  'UnknownPrincipal',
  'NoAuthnContext',
  'InvalidNameIDPolicy',
  'RequestUnsupported',
  'Requester',
  'Responder',
]

const OAUTH_CODE = /^[\x20\x21\x23-\x5b\x5d-\x7e]+$/

// Picks the error the app receives instead of a signed-in user: an OIDC
// `error` with its `error_description`, or a SAML status with its message.
export const errorDialog = component('mock-sso-error-dialog', {
  setup: (self, { open, protocol, onSubmit }) => {
    const saml = protocol === 'saml'
    return dialog({
      title: 'Return an error',
      open,
      content: () => {
        const code = comboBox({
          field: 'code',
          label: saml ? 'Status code' : 'Error code',
          options: saml ? SAML_ERRORS : OIDC_ERRORS,
          custom: true,
          required: true,
          help: saml
            ? 'A second-level status such as AuthnFailed, or a full status URN.'
            : 'Sent as the error parameter. Any code works.',
          validate: (value) =>
            OAUTH_CODE.test(String(value ?? '').trim()) ? null : 'Use printable characters',
        })
        delay(self, 50, () => code.focus())
        return form(
          {
            initialValues: { code: saml ? 'AuthnFailed' : 'access_denied', message: '' },
            onSubmit: async (values) => {
              await onSubmit({ code: values.code.trim(), message: values.message.trim() })
              open.set(false)
            },
          },
          code,
          textField({
            field: 'message',
            label: saml ? 'Status message' : 'Error description',
            rows: 2,
            placeholder: saml ? 'The user is not allowed here' : 'The user denied the request',
          }),
          flex(
            { horizontalAlign: 'end', gap: 2 },
            button({ variant: 'ghost', events: { click: () => open.set(false) } }, 'Close'),
            button({ variant: 'danger', submit: true }, 'Return error'),
          ),
        )
      },
    })
  },
})

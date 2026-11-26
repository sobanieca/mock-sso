import { component } from 'imp'
import { div, span } from 'imp/html'
import { button, heading, text } from 'imp/std'
import { card, tag } from 'imp/std/display'
import { checkbox, codeEditor, form, select, submitForm, textField } from 'imp/std/inputs'
import { flex, stack } from 'imp/std/layout'

const PROTOCOLS = { oidc: 'OpenID Connect', saml: 'SAML 2.0' }
const MODES = ['query', 'fragment', 'form_post']

const pretty = (value) => JSON.stringify(value, null, 2)

const narrow = () => matchMedia('(max-width: 40rem)').matches

const editorRows = (rows) => (narrow() ? Math.min(rows, 10) : rows)

const touchOnly = () => matchMedia('(hover: none)').matches

const jsonObject = (source) => {
  try {
    const value = JSON.parse(source)
    return value && typeof value === 'object' && !Array.isArray(value)
      ? null
      : 'Enter a JSON object'
  } catch {
    return 'Enter valid JSON'
  }
}

const saml = {
  initialValues: (draft) => ({
    action: draft.action,
    relayState: draft.relayState ?? '',
    xml: draft.xml,
    signAssertion: draft.signAssertion,
    signResponse: draft.signResponse,
  }),
  fields: () => [
    textField({
      field: 'action',
      label: 'Posted to',
      required: true,
      help: 'The assertion consumer service URL the browser posts the response to.',
    }),
    textField({ field: 'relayState', label: 'RelayState', help: 'Left out when empty.' }),
    codeEditor({
      field: 'xml',
      label: 'SAMLResponse',
      language: 'xml',
      rows: editorRows(22),
      lineNumbers: true,
      required: true,
      help: 'The response before it is signed. mock-sso writes it in canonical form and signs what you tick below.',
    }),
    flex(
      { gap: 4, wrap: true },
      checkbox({ field: 'signAssertion', label: 'Sign the assertion' }),
      checkbox({ field: 'signResponse', label: 'Sign the response' }),
    ),
  ],
  response: (values) => ({ ...values }),
}

const oidc = {
  initialValues: (draft) => ({
    redirectUri: draft.redirectUri,
    responseMode: draft.responseMode,
    params: pretty(draft.params),
    tokenStatus: draft.token?.status,
    tokenBody: draft.token ? pretty(draft.token.body) : '',
  }),
  fields: (draft) => [
    textField({ field: 'redirectUri', label: 'Redirect URI', required: true }),
    select({ field: 'responseMode', label: 'Response mode', options: MODES }),
    codeEditor({
      field: 'params',
      label: 'Parameters',
      language: 'json',
      rows: editorRows(14),
      lineNumbers: true,
      required: true,
      validate: jsonObject,
      help: 'Sent to the redirect URI. Claims under id_token and access_token are signed as JWTs, a string is sent as it is. at_hash and c_hash are added unless you set them.',
    }),
    draft.token
      ? stack(
          { gap: 3 },
          heading({ level: 2 }, 'Token endpoint'),
          text(
            { tone: 'secondary' },
            'What POST /oidc/token answers when the app redeems the code above, once.',
          ),
          textField({
            field: 'tokenStatus',
            label: 'Status',
            type: 'number',
            min: 100,
            max: 599,
            step: 1,
            required: true,
          }),
          codeEditor({
            field: 'tokenBody',
            label: 'Body',
            language: 'json',
            rows: editorRows(14),
            lineNumbers: true,
            required: true,
            validate: jsonObject,
            help: 'id_token and access_token given as claims are signed as JWTs. A refresh_token works with the refresh token grant.',
          }),
        )
      : null,
  ],
  response: (values, draft) => ({
    redirectUri: values.redirectUri,
    responseMode: values.responseMode,
    params: JSON.parse(values.params),
    token: draft.token
      ? { status: values.tokenStatus, body: JSON.parse(values.tokenBody) }
      : undefined,
  }),
}

const sendOnControlEnter = (event) => {
  if ((event.ctrlKey || event.metaKey) && event.key === 'Enter') {
    event.preventDefault()
    submitForm(event)
  }
}

// The response of a sign-in before it goes back to the app: the SAML XML, or
// the OIDC redirect parameters and the answer of the token endpoint.
export const responseEditor = component('mock-sso-response-editor', {
  styles: `:host { display: block; }`,
  setup: (self, { draft, app, onSend, onBack }) => {
    const protocol = draft.protocol === 'saml' ? saml : oidc
    return card(
      {
        header: stack(
          { gap: 1 },
          flex(
            { horizontalAlign: 'justify', verticalAlign: 'center', wrap: true, gap: 2 },
            heading({ level: 1 }, 'Edit the response'),
            tag({ size: 'sm', color: 'indigo' }, PROTOCOLS[draft.protocol]),
          ),
          text({ tone: 'secondary' }, 'to ', text({ inline: true, weight: 'bold' }, app)),
        ),
      },
      div(
        { events: { keydown: sendOnControlEnter } },
        form(
          {
            initialValues: protocol.initialValues(draft),
            onSubmit: (values) => onSend(protocol.response(values, draft)),
            errorMessage: (error) => error.body?.message ?? error.message,
          },
          ...protocol.fields(draft),
          flex(
            { horizontalAlign: 'justify', verticalAlign: 'center', gap: 2, wrap: true },
            touchOnly() ? span() : text({ tone: 'secondary', size: 'sm' }, 'Ctrl+Enter send'),
            flex(
              { gap: 2, horizontalAlign: 'end' },
              button({ variant: 'ghost', events: { click: onBack } }, 'Back'),
              button({ variant: 'primary', submit: true }, 'Send'),
            ),
          ),
        ),
      ),
    )
  },
})

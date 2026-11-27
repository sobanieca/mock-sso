import { component } from 'imp'
import { div } from 'imp/html'
import { useHttpClient } from 'imp/http'
import { luKeyRound, luShieldCheck } from 'imp/icons'
import { leaveFor } from '../lib/delivery.js'
import { launchUrl } from '../lib/launch.js'
import { initState, useState } from 'imp/state'
import { button, heading, icon, text } from 'imp/std'
import { card, codeBlock, descriptionList, tag } from 'imp/std/display'
import { loader, notice } from 'imp/std/feedback'
import { flex, stack } from 'imp/std/layout'
import { challengeOf, decodeJwt, randomString } from './pkce.js'
import { authnRequestUrl, PLAYGROUND_SP, prettyXml, readResponse } from './saml-request.js'

const CLIENT_ID = 'mock-sso-playground'
const json = (value) => JSON.stringify(value, null, 2)

const playgroundUrl = () => `${location.origin}/playground`

const startOidc = async (pending, { loginHint, initiated = false } = {}) => {
  const verifier = randomString()
  const state = randomString()
  const nonce = randomString()
  pending.set({ verifier, state, nonce, initiated })
  const { challenge, method } = await challengeOf(verifier)
  const query = new URLSearchParams({
    client_id: CLIENT_ID,
    redirect_uri: playgroundUrl(),
    response_type: 'code',
    scope: 'openid profile email offline_access',
    state,
    nonce,
    code_challenge: challenge,
    code_challenge_method: method,
  })
  if (loginHint) query.set('login_hint', loginHint)
  leaveFor(`/oidc/authorize?${query}`)
}

// mock-sso sends the browser to the playground with iss, as to the login
// initiation endpoint of an app.
const initiateOidc = () =>
  leaveFor(launchUrl('/oidc/initiate-login', { initiate_login_uri: playgroundUrl() }))

const startSaml = async () => leaveFor(await authnRequestUrl(location.origin, 'playground'))

const initiateSaml = () =>
  leaveFor(
    launchUrl('/saml/idp-initiated', {
      acs: `${location.origin}/playground/saml`,
      audience: PLAYGROUND_SP,
      relay_state: 'idp-initiated',
    }),
  )

// The login initiation endpoint of the playground: an iss of this server
// starts the code flow, with the login hint.
const initiatedLogin = component('mock-sso-playground-initiated', {
  setup: (self, { pending, query }) => {
    let started = false
    return useState(self, 'mocksso.info').view((info) => {
      if (info === undefined) return loader({ label: 'Loading' })
      if (query.iss !== info.oidc.issuer) {
        return notice(
          { kind: 'error', title: 'Unknown issuer' },
          `The sign-in was started by ${query.iss}, not by ${info.oidc.issuer}.`,
        )
      }
      if (!started) startOidc(pending, { loginHint: query.login_hint, initiated: true })
      started = true
      return loader({ label: 'Starting the sign-in' })
    })
  },
})

const oidcResult = async (api, pending, query) => {
  if (query.error) {
    return notice({ kind: 'warning', title: query.error }, query.error_description ?? '')
  }
  const expected = pending.get()
  if (!expected || expected.state !== query.state) {
    return notice(
      { kind: 'error', title: 'The state does not match' },
      'Start the sign-in again from this page.',
    )
  }
  pending.set(null)
  const tokens = await api.post('/oidc/token', {
    body: new URLSearchParams({
      grant_type: 'authorization_code',
      code: query.code,
      redirect_uri: playgroundUrl(),
      client_id: CLIENT_ID,
      code_verifier: expected.verifier,
    }),
  })
  const userinfo = await api.get('/oidc/userinfo', {
    headers: { authorization: `Bearer ${tokens.access_token}` },
  })
  const idToken = decodeJwt(tokens.id_token)
  const started = expected.initiated ? 'Started by mock-sso (third-party initiated login). ' : ''
  return stack(
    { gap: 4 },
    notice(
      { kind: 'success', title: `Signed in as ${idToken.email}` },
      started
        + (idToken.nonce === expected.nonce
          ? 'The code was exchanged with PKCE, and the nonce of the ID token matches.'
          : 'The nonce of the ID token does not match.'),
    ),
    card(
      { header: heading({ level: 2 }, 'ID token claims') },
      codeBlock({ language: 'json', code: json(idToken) }),
    ),
    card(
      { header: heading({ level: 2 }, 'UserInfo response') },
      codeBlock({ language: 'json', code: json(userinfo) }),
    ),
    card(
      { header: heading({ level: 2 }, 'Access token claims') },
      codeBlock({ language: 'json', code: json(decodeJwt(tokens.access_token)) }),
    ),
    card(
      { header: heading({ level: 2 }, 'Token response') },
      codeBlock({ language: 'json', code: json(tokens) }),
    ),
  )
}

const samlResult = async (api, id) => {
  const { xml } = await api.get(`/api/playground/saml/${encodeURIComponent(id)}`)
  const response = readResponse(xml)
  const success = response.status === 'Success'
  const started = response.inResponseTo
    ? ''
    : 'IdP-initiated: the response answers no AuthnRequest. '
  return stack(
    { gap: 4 },
    success
      ? notice(
          { kind: 'success', title: `Signed in as ${response.nameId}` },
          `${started}The response holds ${response.signatures} signatures (the response and the assertion).`,
        )
      : notice(
          { kind: 'warning', title: `Status: ${response.status}` },
          'The sign-in was cancelled.',
        ),
    success
      && card(
        { header: heading({ level: 2 }, 'Assertion') },
        descriptionList({
          items: [
            { term: 'NameID', details: response.nameId },
            { term: 'NameID format', details: response.nameIdFormat },
            { term: 'Audience', details: response.audience },
            ...response.attributes.map((attribute) => ({
              term: attribute.name,
              details: attribute.values.join(', '),
            })),
          ],
        }),
      ),
    card(
      { header: heading({ level: 2 }, 'SAML response') },
      codeBlock({ language: 'xml', code: prettyXml(xml) }),
    ),
  )
}

const resultView = component('mock-sso-playground-result', {
  loading: () => loader({ label: 'Loading' }),
  setup: async (self, { pending, query }) => {
    if (query.iss) return initiatedLogin({ pending, query })
    const api = useHttpClient(self, 'mocksso.api')
    if (query.saml) return samlResult(api, query.saml)
    return oidcResult(api, pending, query)
  },
})

export const playgroundScreen = component('mock-sso-playground-screen', {
  styles: `
    :host { display: block; max-inline-size: 60rem; }
    .page {
      display: grid;
      grid-template-columns: minmax(0, 1fr);
      gap: var(--imp-space-5, 24px);
    }
    .choices {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(18rem, 1fr));
      gap: var(--imp-space-3, 12px);
    }
  `,
  setup: (self, query) => {
    const pending = initState(self, 'mocksso.playground.pending', null, { persist: true })
    const hasResult = Boolean(query.code || query.error || query.saml || query.iss)
    return div(
      { class: 'page' },
      stack(
        { gap: 2 },
        heading({ level: 1 }, 'Playground'),
        text(
          { tone: 'secondary' },
          'Sign in against this server as an app would, and see what the app receives.',
        ),
      ),
      div(
        { class: 'choices' },
        card(
          {
            header: flex(
              { gap: 2, verticalAlign: 'center' },
              icon(luKeyRound),
              heading({ level: 2 }, 'OpenID Connect'),
            ),
          },
          stack(
            { gap: 3 },
            text(
              { tone: 'secondary' },
              `Authorization code with PKCE, as the client ${CLIENT_ID}.`,
            ),
            flex(
              { gap: 2, wrap: true },
              button(
                { variant: 'primary', events: { click: () => startOidc(pending) } },
                'Sign in with OIDC',
              ),
              button({ events: { click: initiateOidc } }, 'Start from mock-sso'),
            ),
          ),
        ),
        card(
          {
            header: flex(
              { gap: 2, verticalAlign: 'center' },
              icon(luShieldCheck),
              heading({ level: 2 }, 'SAML 2.0'),
            ),
          },
          stack(
            { gap: 3 },
            text(
              { tone: 'secondary' },
              `An AuthnRequest over HTTP-Redirect, from ${PLAYGROUND_SP}.`,
            ),
            flex(
              { gap: 2, wrap: true },
              button({ variant: 'primary', events: { click: startSaml } }, 'Sign in with SAML'),
              button({ events: { click: initiateSaml } }, 'IdP-initiated'),
            ),
          ),
        ),
      ),
      hasResult
        ? stack(
            { gap: 3 },
            flex(
              { gap: 2 },
              heading({ level: 2 }, 'Result'),
              tag({ size: 'sm' }, query.saml ? 'SAML' : 'OIDC'),
            ),
            resultView({ pending, query }),
          )
        : null,
    )
  },
})

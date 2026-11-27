import { component } from 'imp'
import { div } from 'imp/html'
import { useState } from 'imp/state'
import { heading, link, text } from 'imp/std'
import { card, codeBlock, descriptionList, tag } from 'imp/std/display'
import { loader, notice } from 'imp/std/feedback'
import { flex, stack, tabs } from 'imp/std/layout'
import { app } from '../app-map.js'
import { oidcLaunch } from './oidc-launch.js'
import { samlLaunch } from './saml-launch.js'
import { settingRow } from './setting-row.js'

const oidcEnv = (oidc) => `
OIDC_ISSUER=${oidc.issuer}
OIDC_CLIENT_ID=my-app
OIDC_CLIENT_SECRET=any-secret
OIDC_SCOPES="openid profile email offline_access"
`

const trustCommands = (url) => `
# Download the CA on the machine that calls mock-sso
curl -fsSk ${url} -o mock-sso-ca.pem

# Linux: curl, OpenSSL, Go, .NET (Python requests: REQUESTS_CA_BUNDLE=/etc/ssl/certs/ca-certificates.crt)
sudo cp mock-sso-ca.pem /usr/local/share/ca-certificates/mock-sso.crt && sudo update-ca-certificates

# Chrome on Linux (its own store)
certutil -d sql:$HOME/.pki/nssdb -A -t C,, -n mock-sso -i mock-sso-ca.pem

# macOS: Safari, Chrome and native apps
sudo security add-trusted-cert -d -r trustRoot -k /Library/Keychains/System.keychain mock-sso-ca.pem

# Windows (as administrator)
certutil -addstore -f Root mock-sso-ca.pem

# Node.js and Java keep their own list
NODE_EXTRA_CA_CERTS=mock-sso-ca.pem node app.js
keytool -importcert -cacerts -alias mock-sso -file mock-sso-ca.pem -storepass changeit -noprompt
`

const sslPanel = (ssl) =>
  stack(
    { gap: 5 },
    notice(
      { title: 'Trust the certificate authority once' },
      'mock-sso serves HTTPS with a certificate of its own certificate authority, kept in ~/.mock-sso/ssl-ca.pem. Trust it on every machine that calls mock-sso: the browser, and the server of your app, which fetches the tokens, the JWKS and the metadata. Firefox has its own store: Settings, Certificates, Import.',
    ),
    card(
      { header: heading({ level: 2 }, 'Certificate authority') },
      stack(
        { gap: 4 },
        settingRow({
          label: 'Download URL',
          value: ssl.certificate,
          help: 'A new tunnel address gets a new server certificate from the same authority, so it is trusted already.',
        }),
        codeBlock({ language: 'bash', label: 'Trust it', code: trustCommands(ssl.certificate) }),
        codeBlock({ language: 'text', label: 'mock-sso-ca.pem', code: ssl.pem }),
      ),
    ),
  )

const oidcPanel = (oidc) =>
  stack(
    { gap: 5 },
    notice(
      { title: 'Any client works' },
      'Every client ID, client secret and redirect URI is accepted. Most libraries need only the issuer: they read the rest from the discovery document.',
    ),
    card(
      { header: heading({ level: 2 }, 'Endpoints') },
      stack(
        { gap: 4 },
        settingRow({ label: 'Issuer', value: oidc.issuer }),
        settingRow({ label: 'Discovery document', value: oidc.discovery }),
        settingRow({ label: 'Authorization endpoint', value: oidc.authorization }),
        settingRow({ label: 'Token endpoint', value: oidc.token }),
        settingRow({ label: 'UserInfo endpoint', value: oidc.userinfo }),
        settingRow({ label: 'JWKS URI', value: oidc.jwks }),
        settingRow({ label: 'End session endpoint', value: oidc.endSession }),
        settingRow({ label: 'Introspection endpoint', value: oidc.introspection }),
        settingRow({
          label: 'Third-party initiated login',
          value: `${oidc.initiateLogin}?initiate_login_uri=<login url>&login_hint=<email>&target_link_uri=<url>`,
          help: 'Sends the browser to the login initiation endpoint of the app with iss (OpenID Connect Core, section 4).',
        }),
      ),
    ),
    card(
      {
        header: stack(
          { gap: 1 },
          heading({ level: 2 }, 'Start a sign-in from mock-sso'),
          text(
            { tone: 'secondary' },
            'For an app with a login initiation endpoint: it gets iss and sends an authorization request. A login hint selects that user on the login page.',
          ),
        ),
      },
      oidcLaunch(),
    ),
    card(
      { header: heading({ level: 2 }, 'Client') },
      stack(
        { gap: 4 },
        settingRow({
          label: 'Client ID',
          value: 'my-app',
          help: 'Any value. It becomes the audience of the ID token.',
        }),
        settingRow({
          label: 'Client secret',
          value: 'any-secret',
          help: 'Any value, or none for a public client.',
        }),
        descriptionList({
          items: [
            { term: 'Flows', details: 'Authorization code with PKCE, implicit, hybrid' },
            {
              term: 'Grants',
              details: 'authorization_code, refresh_token, client_credentials, password',
            },
            { term: 'Response modes', details: 'query, fragment, form_post' },
            { term: 'Scopes', details: oidc.scopes.join(', ') },
            { term: 'Signing', details: `RS256, key ID ${oidc.kid}` },
            {
              term: 'Audience',
              details:
                'Add audience=<api> to the authorization request to set the aud of the access token',
            },
          ],
        }),
        codeBlock({ language: 'ini', label: '.env', code: oidcEnv(oidc) }),
      ),
    ),
    card(
      { header: heading({ level: 2 }, 'Public key') },
      stack(
        { gap: 3 },
        text(
          { tone: 'secondary' },
          'For an API that verifies access tokens with a fixed key instead of the JWKS URI.',
        ),
        codeBlock({ language: 'text', label: 'public-key.pem', code: oidc.publicKey }),
      ),
    ),
  )

const samlPanel = (saml) =>
  stack(
    { gap: 5 },
    notice(
      { title: 'Any service provider works' },
      'The audience of the assertion is the Issuer of the AuthnRequest, and the response goes to its AssertionConsumerServiceURL. When the service provider sends no address, use the SSO URL with ?acs=<your ACS URL>.',
    ),
    card(
      { header: heading({ level: 2 }, 'Identity provider') },
      stack(
        { gap: 4 },
        settingRow({
          label: 'Metadata URL',
          value: saml.metadata,
          help: 'Most service providers need only this.',
        }),
        settingRow({ label: 'Entity ID (issuer)', value: saml.entityId }),
        settingRow({
          label: 'SSO URL',
          value: saml.sso,
          help: 'HTTP-Redirect and HTTP-POST bindings.',
        }),
        settingRow({
          label: 'IdP-initiated sign-in',
          value: `${saml.idpInitiated}?acs=<acs url>&audience=<sp entity id>&relay_state=<state>`,
          help: 'Starts a sign-in from mock-sso, with no AuthnRequest. name_id_format picks the NameID format.',
        }),
        settingRow({ label: 'Certificate fingerprint (SHA-256)', value: saml.sha256 }),
        settingRow({ label: 'Certificate fingerprint (SHA-1)', value: saml.sha1 }),
      ),
    ),
    card(
      {
        header: stack(
          { gap: 1 },
          heading({ level: 2 }, 'Start an IdP-initiated sign-in'),
          text(
            { tone: 'secondary' },
            'Pick a user, and mock-sso posts an unsolicited response (no InResponseTo) to the ACS URL.',
          ),
        ),
      },
      samlLaunch({ nameIdFormats: saml.nameIdFormats }),
    ),
    card(
      { header: heading({ level: 2 }, 'Signing certificate') },
      codeBlock({ language: 'text', label: 'certificate.pem', code: saml.certificate }),
    ),
    card(
      { header: heading({ level: 2 }, 'Assertion') },
      descriptionList({
        items: [
          { term: 'Signature', details: 'Response and assertion, RSA-SHA256, exclusive C14N' },
          { term: 'NameID', details: 'The email; the sub for the persistent format' },
          { term: 'NameID formats', details: saml.nameIdFormats.join(', ') },
          {
            term: 'Attributes',
            details:
              'email, name, given_name, family_name, preferred_username and every attribute of the user. An array gives several values.',
          },
        ],
      }),
    ),
  )

const header = (info) =>
  stack(
    { gap: 2 },
    flex(
      { gap: 2, verticalAlign: 'center', wrap: true },
      heading({ level: 1 }, 'Connect your app'),
      info.tunnel ? tag({ color: 'green' }, 'Tunnel') : tag({ color: 'indigo' }, 'Local'),
      info.ssl ? tag({ color: 'green' }, 'SSL') : null,
      tag({ size: 'sm' }, `v${info.version}`),
    ),
    text(
      { tone: 'secondary' },
      'mock-sso is an identity provider for development. Point your app at it, then pick who signs in on the ',
      link({ href: app.users.href() }, 'login page'),
      '. Try it on the ',
      link({ href: app.playground.href() }, 'playground'),
      '.',
    ),
    info.tunnel
      ? null
      : text(
          { tone: 'secondary', size: 'sm' },
          `To test an app on the internet, start a tunnel to port ${info.port} and run mock-sso -p ${info.port} --tunnel <public url>. Add --ssl to serve HTTPS.`,
        ),
  )

export const setupScreen = component('mock-sso-setup-screen', {
  styles: ':host { display: block; max-inline-size: 60rem; }',
  setup: (self) =>
    div(
      useState(self, 'mocksso.info').view((info) =>
        info === undefined
          ? loader({ label: 'Loading' })
          : stack(
              { gap: 5 },
              header(info),
              tabs({
                label: 'Protocol',
                items: [
                  { id: 'oidc', label: 'OpenID Connect', content: oidcPanel(info.oidc) },
                  { id: 'saml', label: 'SAML 2.0', content: samlPanel(info.saml) },
                  ...(info.ssl ? [{ id: 'ssl', label: 'SSL', content: sslPanel(info.ssl) }] : []),
                ],
              }),
            ),
      ),
    ),
})

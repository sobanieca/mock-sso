# Changelog

## 0.1.0

- First release: a SAML 2.0 and OpenID Connect identity provider for development, in one binary.
- OpenID Connect: discovery, JWKS, the code flow with PKCE, implicit and hybrid flows, `form_post`,
  refresh tokens, client credentials, the password grant, UserInfo, introspection, revocation and
  logout. Any client ID, secret and redirect URI is accepted.
- Third-party initiated OIDC login (OpenID Connect Core, section 4):
  `/oidc/initiate-login?initiate_login_uri=<url>` sends the browser to the login initiation
  endpoint of the app with `iss`, and `login_hint` and `target_link_uri` when given. `login_hint`
  on the authorization request selects that user (by email or `sub`) on the login page.
- SAML 2.0: metadata, the HTTP-Redirect and HTTP-POST bindings, IdP-initiated sign-in, and a
  signed response with a signed assertion.
- A login page to pick who signs in, with the users kept in the browser, the last used user first
  and keyboard shortcuts. Users can be seeded with `--users <file>` and `--user <email>`. It works
  on a phone as well as on a desktop.
- Error (or `X`) on the login page returns an error of your choice instead of a user: an OIDC
  `error` with its `error_description`, or a SAML status with its message.
- "Edit the response before it is sent" on the login page (or `R`) shows the response of a
  sign-in or of an error before it goes back to the app. SAML: the `Response` XML, the address it
  is posted to and the `RelayState`; mock-sso writes the edited XML in canonical form and signs the
  assertion and the response as you choose. OIDC: the redirect URI, the response mode and the
  parameters, with tokens as claims that are signed on send, and for a code the status and the
  body of the token endpoint.
- The login API (`GET` and `POST /api/logins/<id>`) for scripts and tests: a user, `cancel`, an
  `error`, `draft: true` and `{ response }`.
- `--tunnel <url>` makes every URL the public address of a tunnel.
- A setup page with every value to paste into an app, and forms that start a third-party initiated
  OIDC login and an IdP-initiated SAML sign-in. A playground that signs in against the server, from
  the app or from mock-sso.
- Everything mock-sso keeps is in `~/.mock-sso`: the binary, the signing key and the update check.
- `mock-sso skill [--init]` for AI agents, `mock-sso update`, and `scripts/smoke-test.sh` to check
  a running instance.

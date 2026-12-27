# Changelog

## 0.2.1

- Dependency updates. `mock-sso update` downloads with TLS by `aws-lc-rs`, which has post-quantum key
  exchange.

## 0.2.0

- Breaking change: `--auth` is removed. Hiding a public address is the job of the tunnel:
  `tunnelr --secret-path` (0.7.0) prints an address with a secret and drops every request without
  it. Pass that address to mock-sso, `--tunnel http://1.2.3.4:30185/<secret>`, and every URL carries
  the secret as before. `~/.mock-sso/auth-secret` is no longer used and can be deleted.

## 0.1.9

- A binary for Android on arm64, so mock-sso runs in Termux. The install script and `mock-sso update` pick
  it. The arm64 Linux binary did not start there (`Could not find a PHDR: broken executable?`).

## 0.1.8

- The user interface is built with imp 0.1.20.

## 0.1.7

- The setup page shows its copy buttons again: the user interface is built with imp 0.1.18 (the pin
  had stayed on 0.1.6, which drops the `copy` option of text fields).
- `--auth`: mock-sso answers only requests whose path starts with a secret, `<base>/<secret>/...`,
  and closes every other connection with no answer, so a public tunnel address shows nothing. The
  issuer, the endpoints, the metadata and the entity ID carry the secret, so the app needs nothing
  else. Opening `<base>/<secret>` sets an HttpOnly cookie that lets the browser reach the pages.
  The secret is 128 random bits, made on the first `--auth` start and kept in
  `~/.mock-sso/auth-secret`; delete the file for a new one. `--auth` is kept with the options of
  the last start, and the agent commands send the secret themselves.

## 0.1.6

- The users live in one file: `--users <file>` if given, else `~/.mock-sso/users/<port>.json`,
  which starts with Jane Doe and John Doe. Changes on the page are written to that file, a JSON
  array of `{ email, name, sub, attributes }`; no list lives in the browser any more. A `--users`
  file is the whole list, and is given once. The file of a port of an earlier version is not read:
  delete it.
- `--lock`: the users cannot be added, edited or removed.
- The user of the last sign-in is kept in memory and comes first, then the order of the file.
- Removed `-u`/`--user <email>`: put the user in the users file.
- The copy buttons of the setup page line up with their fields: the user interface is built with
  imp 0.1.16, whose read-only text fields take a joined copy button.

## 0.1.5

- Agent mode: `mock-sso --agent` shows no login page and no setup page. Every sign-in
  (`/oidc/authorize`, `/saml/sso`, `/saml/idp-initiated`) is answered right away with the answer
  that is set, so a person can leave the identity provider to their coding agent. The answer lives
  in memory: each start begins with the first user of `--users` or `--user`, else Jane Doe.
  `--agent` is not kept with the options of the last start: a plain `mock-sso` shows the login
  page, and `mock-sso --agent` alone starts agent mode with the other options of the last start,
  such as the tunnel.
- Commands set the answer of a running agent mode: `mock-sso user <email> [--name] [--sub]
  [--attr name=value]...` (or the user as JSON), `mock-sso error <code> [<message>]`,
  `mock-sso cancel`, `mock-sso response [<merge patch>] [--replace <from> <to>]...` to edit the
  response as on the login page, `mock-sso status` for the answer and the last 20 sign-ins with
  what was sent back, and `mock-sso reset`. They take `-p <port>`, else the port of the last start,
  and use `GET`/`PUT`/`DELETE /api/agent`.
- The skill (`mock-sso skill`, `--init`) teaches agents the agent mode; `mock-sso update` rewrites
  the generated skill files.

## 0.1.4

- `mock-sso` without options starts with the options of the last start, such as `--tunnel`, and
  prints them. They are kept in `~/.mock-sso/last-command.json` (the tunnel address in full,
  `--users` files as absolute paths). Options replace them all; `--tunnel ""` starts without a
  tunnel, so `mock-sso --tunnel ""` is a plain local start.
- `--ssl` is removed: mock-sso serves plain HTTP. For HTTPS, use a tunnel that serves HTTPS with a
  trusted certificate and pass its address: `--tunnel https://sso.example.com`. The certificate
  authority files of `--ssl` (`~/.mock-sso/ssl-*.pem`) are no longer used and can be deleted.

## 0.1.3

- Without a `--users` file, mock-sso keeps the users of the login page in
  `~/.mock-sso/users/<port>.json` instead of the browser, so every browser, private window and
  tunnel address of a port sees the same list, also after a restart. With `--users` the users live
  in the browser (localStorage) as before.

## 0.1.2

- The user interface is built with imp 0.1.6.

## 0.1.1

- `--tunnel` takes an address without a scheme, such as `1.2.3.4:30185` of a tunnelr tunnel, and
  reaches it over `http://` (`https://` with `--ssl`).
- `--ssl` serves HTTPS. mock-sso makes its own certificate authority on the first run and keeps
  it in `~/.mock-sso/ssl-ca.pem`, with a server certificate for localhost and the tunnel host; a
  new tunnel host gets a new server certificate from the same authority, so it is trusted once.
  The setup page has an SSL tab with the commands that trust it, `/ssl/ca.pem` serves it, and a
  plain `http://` request is redirected to `https://`.
  On start, `--ssl` prints where to download the authority (`<base url>/ssl/ca.pem`) and how
  to trust it in the app, for example with `NODE_EXTRA_CA_CERTS`.
- Seeded users show up on a plain `http://` tunnel address: the user interface no longer uses
  `crypto.randomUUID`, which browsers offer only on https and localhost. The playground falls back
  to the `plain` PKCE method there.
- Two default users are always seeded: Jane Doe (`jane.doe@acme.com`) and John Doe
  (`john.doe@acme.com`), with the standard claims.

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

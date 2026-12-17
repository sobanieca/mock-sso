---
name: mock-sso
description: Test the single sign-on of an app against mock-sso, a local SAML 2.0 and OpenID Connect identity provider. Use when asked to set up, configure or test OIDC, OAuth or SAML login of an app locally or through a tunnel, to sign in as a test user, to make the next sign-in return a given user, error or broken response (agent mode), or to script a sign-in without a browser.
---

# mock-sso

mock-sso is an identity provider for development. It speaks OpenID Connect and SAML 2.0, accepts
any client ID, client secret and redirect URI, and shows a login page where the person picks the
user who signs in. There are no passwords. In agent mode (`--agent`) there is no login page: you set
who signs in, or which error or response comes back, with commands, and every sign-in is answered
with it right away.

## Start it

```bash
mock-sso                                   # the options of the last start (none at first)
mock-sso --tunnel ""                       # http://localhost:9090, without the last options
mock-sso -p 9191                           # another port
mock-sso --users users.json --lock         # the users of a file, read only
mock-sso -p 9090 --tunnel 1.2.3.4:30185   # behind a tunnelr tunnel (http)
mock-sso -p 9090 --tunnel https://sso.example.com   # behind a tunnel that serves https
mock-sso -p 9090 --tunnel https://sso.example.com --auth   # every URL starts with a secret
```

Without options, `mock-sso` starts with the options of its last start
(`~/.mock-sso/last-command.json`), which may be a tunnel: pass options to replace them. `mock-sso`
runs until it is stopped. Start it in the background, and wait until
`http://localhost:<port>/api/info` answers. `--tunnel <url>` makes every URL the public one: start the
tunnel to the same port, then start mock-sso with its URL (an address without a scheme, such as
`1.2.3.4:30185`, is `http://`). mock-sso serves plain HTTP: for HTTPS, use a tunnel that serves
HTTPS and pass its `https://` address. The setup page,
`http://localhost:<port>/`, lists every value with a copy button.

With `--auth` every URL starts with a secret (`<base>/<secret>/...`, kept in
`~/.mock-sso/auth-secret`), and any request without it, `/api/info` included, is dropped with no
answer: read the URLs mock-sso prints, or wait for `<base>/<secret>/api/info`. The setup page is
`http://localhost:<port>/<secret>`; it sets a cookie for the other pages. The agent commands send
the secret themselves.

## Agent mode

Use agent mode when the person tests their app and wants you to decide what the identity provider
answers: they click "Sign in" in their app and land back in it at once, with the user, the error or
the response you set. They never see a page of mock-sso.

```bash
mock-sso --agent -p 9090     # in the background; --users and --tunnel as usual
```

`--agent` shows no login page and no setup page (every page answers a short text). The answer lives
in memory: a new start begins with the first user of the users file (Jane Doe,
`jane.doe@acme.com`, in a new file of a port). `--agent` is never kept with the options of the last start: pass it on every
start. `mock-sso --agent` alone starts with the other options of the last start (the tunnel, the
port, the users file); any other option replaces them all, as without `--agent`.

Set the answer (each command prints it as a sentence; add `-p <port>` when the port is not the one
of the last start):

```bash
mock-sso user ada@example.com --name "Ada Lovelace" --sub 42 \
  --attr groups=admins --attr groups=devs --attr level=3     # groups: ["admins","devs"], level: 3
mock-sso user '{"email":"ada@example.com","attributes":{"roles":["admin"]}}'
mock-sso error consent_required "Ask for consent again"   # OIDC error and error_description
mock-sso error RequestDenied "No access"                  # SAML status (or a full status URN)
mock-sso cancel                                           # OIDC access_denied, SAML AuthnFailed
mock-sso response '<merge patch>' [--replace <from> <to>]...   # edit the response (below)
mock-sso status                                           # the answer and the last 20 sign-ins
mock-sso reset                                            # back to the default user
```

`--attr` can repeat: a repeated name makes a list. A value that is JSON other than a string (`3`,
`true`, `null`, `["a"]`, `{...}`) is read as JSON; anything else is a string. `mock-sso user
<email>` starts from the user of that email in the users file: the options replace its fields and add to its
attributes. The answer applies to every sign-in until it is changed, for OIDC and SAML alike.

`mock-sso response` edits the response of the user or the error that is set, the way the person
edits it on the login page. Its JSON is a merge patch (RFC 7386: objects merge, `null` removes a
key, anything else replaces) on the draft of the response:

- OIDC: `{ params, token }`. `params` are the parameters sent back to the redirect URI (`code`,
  `state`, and `id_token` / `access_token` as objects of claims for the implicit and hybrid
  flows). `token` is `{ status, body }`, what the token endpoint answers for the code, with
  `access_token` and `id_token` as objects of claims. Claim objects are signed (RS256) as JWTs; a
  string is sent as it is (an invalid token: `"id_token":"not-a-jwt"`). `redirectUri` and
  `responseMode` can change too.
- SAML: `{ xml, signAssertion, signResponse, action, relayState }`. `--replace <from> <to>`
  replaces text in the response XML in canonical form (no indentation, the form `mock-sso status`
  shows) before it is signed; a text that is not there fails the sign-in, and `status` says why.

Each `mock-sso response` call replaces the edits; without arguments it removes them. `user`,
`error` and `cancel` clear them. A cancel cannot be edited: use `error access_denied` instead.
The patch can be read from a file (`@patch.json`) or stdin (`-`).

```bash
mock-sso response '{"token":{"body":{"id_token":{"exp":0}}}}'             # expired (code flow)
mock-sso response '{"params":{"id_token":{"exp":0}}}'                      # expired (implicit)
mock-sso response '{"token":{"body":{"id_token":{"aud":"another-app","nonce":null}}}}'
mock-sso response '{"token":{"status":400,"body":{"error":"invalid_grant","access_token":null,"id_token":null,"refresh_token":null,"token_type":null,"expires_in":null,"scope":null}}}'
mock-sso response '{"params":{"state":"tampered"}}'
mock-sso response '{"signAssertion":false,"signResponse":false}'           # unsigned SAML
mock-sso response --replace '<saml:Audience>urn:sp</saml:Audience>' '<saml:Audience>urn:other</saml:Audience>'
```

`mock-sso status` prints JSON: `answer`, `summary` and `signIns`, newest first, each with the time,
the protocol, the app (client ID or SAML audience), the request (`details`), the answer used and
`delivery`, what went back (`{ redirect }` or `{ post: { action, fields } }`, with `samlResponse`
decoded), or `error` when the edited response could not be sent. Read it to check that the app got
what you meant, and to find the text for `--replace`. The commands talk to
`http://localhost:<port>/api/agent` (`GET`; `PUT` with `{ user } | { error: { code, message } } |
{ cancel: true }` and `patch`, `replace: [[from, to]]`; `DELETE` to reset) if you prefer HTTP.

A typical loop: set the answer, ask the person to sign in (or drive the app yourself), read
`mock-sso status` and the app's behaviour, change the answer, repeat.

## Configure an app

The base URL is `http://localhost:<port>`, or the `--tunnel` URL, followed by `/<secret>` with
`--auth`.

OpenID Connect:

| Setting           | Value                                         |
| ----------------- | --------------------------------------------- |
| Issuer            | `<base>`                                      |
| Discovery         | `<base>/.well-known/openid-configuration`     |
| Authorization     | `<base>/oidc/authorize`                       |
| Token             | `<base>/oidc/token`                           |
| UserInfo          | `<base>/oidc/userinfo`                        |
| JWKS              | `<base>/oidc/jwks`                            |
| Logout            | `<base>/oidc/logout`                          |
| Initiate login    | `<base>/oidc/initiate-login?initiate_login_uri=<app login url>` |
| Client ID, secret | anything                                      |

Tokens are RS256 JWTs. Code, implicit and hybrid flows, PKCE (S256, plain), `form_post`, refresh
tokens, `client_credentials` and `password` (any password, the username is the email) work.
`audience` on the authorization request sets the `aud` of the access token. `login_hint` selects
that user on the login page (`loginHint` in `GET /api/logins/<id>`). Third-party initiated login
redirects to `initiate_login_uri` with `iss` (and `login_hint`, `target_link_uri` when given); the
app then sends a normal authorization request.

SAML 2.0:

| Setting           | Value                                   |
| ----------------- | --------------------------------------- |
| Metadata          | `<base>/saml/metadata`                  |
| Entity ID         | `<base>/saml/metadata`                  |
| SSO URL           | `<base>/saml/sso` (Redirect and POST)   |
| Certificate       | in the metadata and on the setup page   |
| IdP-initiated     | `<base>/saml/idp-initiated?acs=<acs url>&audience=<sp entity id>&relay_state=<state>` |

The response and the assertion are signed (RSA-SHA256, exclusive C14N). The audience is the
`Issuer` of the `AuthnRequest`. When the service provider sends no
`AssertionConsumerServiceURL`, use `<base>/saml/sso?acs=<acs url>` as the SSO URL.

## Users

A user is `{ "email", "name", "sub", "attributes": { ... } }`. `sub` defaults to the email.
The attributes become OIDC claims and SAML attributes; an array value gives several SAML values.
Every user also has `email`, `email_verified`, `name`, `given_name`, `family_name` and
`preferred_username`. mock-sso keeps the users in one file, a JSON array of these objects:
`~/.mock-sso/users/<port>.json`, which starts with `jane.doe@acme.com` (Jane Doe) and
`john.doe@acme.com` (John Doe), or the file given with `--users <file>`, which is the whole list.
Read and replace it with `GET`/`PUT /api/users` (`{ users }`), or edit the file: it is read on every
call. With `--lock` the list is read only (`PUT` answers 403).

## Sign in without a browser

Without `--agent`:

The authorization or SSO request redirects to `/login?request=<id>`. Finish it with the API that
the login page uses:

```bash
location=$(curl -s -o /dev/null -w '%{redirect_url}' \
  'http://localhost:9090/oidc/authorize?client_id=app&redirect_uri=http://localhost:3000/cb&response_type=code&scope=openid')
id=${location##*request=}
curl -s -X POST "http://localhost:9090/api/logins/$id" \
  -H 'content-type: application/json' \
  -d '{"user":{"email":"ada@example.com","name":"Ada Lovelace","attributes":{"groups":["admins"]}}}'
# OIDC: {"redirect":"http://localhost:3000/cb?code=...&state=..."}
# SAML and form_post: {"post":{"action":"<acs url>","fields":{"SAMLResponse":"...","RelayState":"..."}}}
```

`{"cancel":true}` instead of `{"user":...}` sends `access_denied` (OIDC) or the `AuthnFailed`
status (SAML). `{"error":{"code":"consent_required","message":"..."}}` sends any error: an OIDC
`error` and `error_description`, or a SAML status (`RequestDenied`, `UnknownPrincipal`, or a full
status URN; a second-level status goes under `Responder`, or `Requester` when it blames the
request) with its `StatusMessage`. The person does the same on the login page with Error (`X`).

To send a response no identity provider would, add `"draft":true` to `{"user":...}` or
`{"error":...}`. The answer is `{"draft":...}`: for SAML `{ action, relayState, xml,
signAssertion, signResponse }` with the unsigned response XML; for OIDC `{ redirectUri,
responseMode, params, token }`, where the tokens in `params` and `token.body` are claim objects
and `token` is `{ status, body }`, what the token endpoint answers for the code. Change it and
post `{"response": <the edited draft>}` to the same URL: SAML XML is written in canonical form and
signed as the flags say; claim objects are signed as JWTs, strings are sent as they are. The
person does the same on the login page with "Edit the response before it is sent" (`R`). For a plain access token, use the password grant:
`curl -d grant_type=password -d username=ada@example.com -d client_id=app <base>/oidc/token`.

## Check that it works

`scripts/smoke-test.sh <base>` in the mock-sso repository runs every flow against a running
instance and verifies the signatures with openssl.

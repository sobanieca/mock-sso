---
name: mock-sso
description: Test the single sign-on of an app against mock-sso, a local SAML 2.0 and OpenID Connect identity provider. Use when asked to set up, configure or test OIDC, OAuth or SAML login of an app locally or through a tunnel, to sign in as a test user, or to script a sign-in without a browser.
---

# mock-sso

mock-sso is an identity provider for development. It speaks OpenID Connect and SAML 2.0, accepts
any client ID, client secret and redirect URI, and shows a login page where the person picks the
user who signs in. There are no passwords.

## Start it

```bash
mock-sso                                   # the options of the last start (none at first)
mock-sso --tunnel ""                       # http://localhost:9090, without the last options
mock-sso -p 9191                           # another port
mock-sso --users users.json -u ada@example.com   # seed users
mock-sso -p 9090 --tunnel 1.2.3.4:30185   # behind a tunnelr tunnel (http)
mock-sso -p 9090 --tunnel https://sso.example.com   # behind a tunnel that serves https
```

Without options, `mock-sso` starts with the options of its last start
(`~/.mock-sso/last-command.json`), which may be a tunnel: pass options to replace them. `mock-sso`
runs until it is stopped. Start it in the background, and wait until
`http://localhost:<port>/api/info` answers. `--tunnel <url>` makes every URL the public one: start the
tunnel to the same port, then start mock-sso with its URL (an address without a scheme, such as
`1.2.3.4:30185`, is `http://`). mock-sso serves plain HTTP: for HTTPS, use a tunnel that serves
HTTPS and pass its `https://` address. The setup page,
`http://localhost:<port>/`, lists every value with a copy button.

## Configure an app

The base URL is `http://localhost:<port>`, or the `--tunnel` URL.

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
`preferred_username`. `jane.doe@acme.com` (Jane Doe) and `john.doe@acme.com` (John Doe) are always
seeded. mock-sso keeps the users in `~/.mock-sso/users/<port>.json` (`GET`/`PUT /api/users`,
`{ users, seededEmails }`), one list per port. Started with `--users <file>`, it keeps no file: the
users live in the browser (localStorage, one list per address). A seeded user is added to the list
once.

## Sign in without a browser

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

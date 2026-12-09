# The login page drives every sign-in

## Context

OIDC and SAML both end with the browser going back to the app: a redirect with a code or tokens,
or a form post (SAML HTTP-POST, OIDC `form_post`). The person picks the user in the page.

## Decision

**`/oidc/authorize`, `/saml/sso` and `/saml/idp-initiated` keep the request in memory and redirect
to `/login?request=<id>`. The page finishes it through a JSON API.**

- `GET /api/logins/<id>` describes the sign-in; `POST /api/logins/<id>` with `{ user }`,
  `{ cancel: true }` or `{ error: { code, message } }` answers `{ redirect }` or `{ post: { action, fields } }`, and the page
  follows it. The server renders no HTML.
- A sign-in can be finished once; it expires after 30 minutes.
- Cancelling answers `access_denied` (OIDC) or a signed response with `AuthnFailed` (SAML).
- An error the person picks is sent as it is: any OAuth error code with its description, or any SAML
  status with its message, so an app's handling of a failed sign-in can be tested. The code is only
  checked to be printable ASCII without `"` and `\`.
- With `draft: true`, a user or an error answers `{ draft }`: the response for the person to edit
  (see [responses-edited-on-the-login-page](responses-edited-on-the-login-page.md)). The edited
  draft comes back as `{ response }`.
- A `login_hint` of the authorization request selects that user; the person still confirms.
- `/oidc/initiate-login` is the one start that skips the page: it only sends the browser to the
  login initiation endpoint of the app with `iss`, and the authorization request that follows
  shows the page.
- Scripts, tests and agents finish sign-ins with the same API, with no browser.
- Agent mode (`--agent`) is the exception: the same requests are answered right away with the
  answer an agent set, with no page (see
  [agent-mode-answers-without-the-login-page](agent-mode-answers-without-the-login-page.md)).

## Consequences

- One code path for the browser and for automation.
- Requests, codes and refresh tokens live in memory: a restart forgets sign-ins that are under way.

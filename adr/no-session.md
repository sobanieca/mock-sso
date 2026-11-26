# mock-sso keeps no session

## Context

A real identity provider remembers who signed in and skips the login page next time. When testing,
the point is usually to sign in as someone else.

## Decision

**Every sign-in shows the login page.**

- `prompt=none` answers `login_required`.
- `/oidc/logout` only sends the browser to `post_logout_redirect_uri` (with the `state`), or to the
  signed-out page. SAML single logout is not offered.
- Enter on the login page signs in as the last used user, so a repeated sign-in is one key.

## Consequences

- No cookies, and no state shared between apps.
- Silent renewal with `prompt=none` does not work; apps refresh with refresh tokens instead.

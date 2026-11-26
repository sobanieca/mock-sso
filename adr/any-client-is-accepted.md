# Any client is accepted

## Context

A real identity provider registers every client and service provider. For testing this is a step
that only slows the setup down, and a mismatch produces errors that are not about the app.

## Decision

**mock-sso accepts every client ID, client secret, redirect URI and service provider.**

- OIDC: the client ID becomes the audience of the ID token. A secret is never checked. A code is
  bound to its client, its redirect URI and its PKCE challenge.
- SAML: the audience is the `Issuer` of the `AuthnRequest`, and the response goes to its
  `AssertionConsumerServiceURL`. `?acs=<url>` on the SSO URL replaces a missing address.
  IdP-initiated sign-ins take the ACS and the audience in the query, and a third-party initiated
  OIDC login takes any `initiate_login_uri`.
- Claims do not depend on the scope: every claim of the user is in the ID token, the access token
  and UserInfo.

## Consequences

- An app works as soon as it points at the issuer or the metadata URL.
- mock-sso cannot test that an app rejects an unknown client.

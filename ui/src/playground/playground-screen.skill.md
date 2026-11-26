# playgroundScreen - the screen at `/playground`: sign in against this server as an app would

```js
playgroundScreen(query)
```

"Sign in with OIDC" runs the code flow with PKCE as the client `mock-sso-playground`, with the
redirect URI `<origin>/playground`; the verifier waits in the persisted state
`mocksso.playground.pending`. Back with `?code=`, `mock-sso-playground-result` exchanges the code
and shows the ID token, UserInfo and access token claims. "Sign in with SAML" sends a deflated
`AuthnRequest` (`saml-request.js`) whose ACS is `/playground/saml`; the server keeps the response
and comes back with `?saml=<id>`, which the result reads from `/api/playground/saml/<id>`.

"Start from mock-sso" is a third-party initiated login: it goes to `/oidc/initiate-login` with
`<origin>/playground` as the `initiate_login_uri`. Back with `?iss=`, `mock-sso-playground-initiated`
checks `iss` against the issuer of `mocksso.info` and starts the code flow with the `login_hint`;
the result says the sign-in was started by mock-sso. "IdP-initiated" goes to
`/saml/idp-initiated` with the playground ACS and `PLAYGROUND_SP`; the result notes a response
with no `InResponseTo`.

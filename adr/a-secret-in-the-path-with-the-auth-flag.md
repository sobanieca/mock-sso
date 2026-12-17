# A secret in the path, with --auth

## Context

Behind a tunnel mock-sso is on a public address that is easy to guess (`viktor-30120.mikr.us`),
and anyone who reaches it can sign in as any user and read the setup page. The address should show
nothing to a stranger.

A secret in the query string (`?auth=<secret>`) cannot carry the sign-ins: the OIDC issuer may have
no query, discovery is `<issuer>/.well-known/openid-configuration`, and the server of the app calls
the token endpoint and the JWKS with no cookie and no header of ours. A password on the pages
alone would leave the endpoints open.

## Decision

**With `--auth`, the base URL ends with a secret, `<base>/<secret>`, and mock-sso answers only a
request whose path starts with it, or that carries it in the `mock-sso-auth` cookie. It closes any
other connection without a response.**

- The secret is the first segment of the path: it is taken out before routing, so every endpoint
  works as before, and every URL mock-sso hands out (issuer, endpoints, metadata, entity ID)
  carries it, with nothing to configure in the app.
- A request with the secret in the path sets the cookie (`HttpOnly; SameSite=Lax; Path=/`, and
  `Secure` behind an `https://` tunnel). It lets the browser reach the pages and the API of the user
  interface, which use paths without the secret (`/login?request=`, `/api/...`), so the user
  interface knows nothing of it. `/<secret>` alone sets the cookie and redirects to `/`.
- No secret: no status, no headers, no body. The handler of `src/http` returns `None` and the
  connection is closed. A tunnel in front may still answer with an error of its own.
- The secret is 128 random bits in hex, made on the first `--auth` start and kept in
  `~/.mock-sso/auth-secret` (mode `0600`), so the URLs an app is set up with survive restarts, as
  the signing key does. Delete the file for a new one. One secret for every port.
- It is compared in constant time. `--auth` is kept with the options of the last start.
- The agent commands read the file and send the cookie: they stay on `localhost` with no secret to
  pass.

## Consequences

- Requests from `localhost` need the secret too: the tunnel client connects from `127.0.0.1`, so
  mock-sso cannot tell a local request from one of the tunnel.
- The secret is in the URLs the app keeps, its logs and the history of the browser. It hides
  mock-sso from strangers; whoever has a URL can still sign in as anyone.
- A malformed request still gets the `400` of the HTTP parser before the secret is checked.

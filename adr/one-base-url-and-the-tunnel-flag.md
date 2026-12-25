# One base URL, set by --tunnel

## Context

mock-sso is used locally and through a tunnel, where an app on the internet reaches it at a public
URL. The OIDC issuer and the SAML entity ID must be one fixed value: tokens and metadata name it,
and apps compare it.

## Decision

**Every URL mock-sso hands out starts with one base URL: `http://localhost:<port>`, or the
address passed with `--tunnel`. An address without a scheme, such as `1.2.3.4:30185` of a TCP
tunnel (tunnelr), is `http://`. mock-sso serves plain HTTP only: HTTPS comes from a tunnel that
serves it, passed with its `https://` address.**

- The base URL is not guessed from `Host` or `X-Forwarded-*` headers: a request through the tunnel
  and one from localhost would get different issuers.
- Redirects inside mock-sso (to the login page, the error page) are relative, so the browser stays
  on the address it used.
- mock-sso listens on `127.0.0.1` only; the tunnel client connects there. With `--tunnel` it
  warns that anyone who reaches the tunnel can sign in.
- Keeping strangers out is the job of the tunnel, not of mock-sso: `tunnelr --secret-path` lets in
  only requests under `/<secret>` and takes the secret out of the path. The `--tunnel` address may
  have a path, so `--tunnel <address>/<secret>` puts it in every URL, and requests from `localhost`
  need no secret.
- mock-sso does not terminate TLS. It once did (`--ssl`, with its own certificate authority), and
  every machine that called it had to trust that authority: the browser, the server of the app,
  and the runtimes that keep their own lists. A tunnel that serves HTTPS with a publicly trusted
  certificate needs nothing trusted, and keeps TLS out of the binary.
- The port defaults to 9090. A start without options reuses the options of the last start, tunnel
  included (see `last-command-in-the-mock-sso-folder.md`); `--tunnel ""` starts without a tunnel.

## Consequences

- Locally, the setup page on `localhost` shows the tunnel URLs to paste into the app.
- An app that reaches mock-sso by another name (such as a container name) needs a tunnel URL
  both it and the browser can reach.

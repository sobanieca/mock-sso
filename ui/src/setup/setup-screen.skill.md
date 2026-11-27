# setupScreen - the screen at `/`: how to connect an app over OpenID Connect or SAML, with copy buttons

```js
setupScreen()
```

Takes no props. Reads `mocksso.info` and shows a loader while it is `undefined`. Two tabs: OpenID
Connect (issuer, endpoints, the `oidcLaunch` form of a third-party initiated sign-in, client,
public key) and SAML 2.0 (metadata, entity ID, SSO URL, fingerprints, the `samlLaunch` form of an
IdP-initiated sign-in, certificate). Every value is a `settingRow`; multi-line values are `codeBlock`s,
which carry their own copy button. A tunnel start (`--tunnel`) shows the Tunnel tag. With `--ssl`
(`info.ssl` is `{ certificate, pem }`) an SSL tag and a third tab show the certificate authority:
its download URL, the commands that trust it, and the PEM.

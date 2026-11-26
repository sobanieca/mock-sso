# oidcLaunch - the form on the OIDC tab of the setup page that starts a third-party initiated sign-in

```js
oidcLaunch()
```

Takes no props. Fields: the login initiation URL of the app (`initiate_login_uri`, required), the
login hint and the target link URI. Start sign-in goes to `/oidc/initiate-login` of this origin
with the filled-in values (`lib/launch.js`); mock-sso sends the browser on to the app with `iss`,
and the app answers with an authorization request. The last values are kept in localStorage as
`mocksso.launch.oidc`.

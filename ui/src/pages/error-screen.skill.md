# errorScreen - the screen at `/error?message=`: a sign-in that could not start

```js
errorScreen(message)
```

The server sends the browser here when a request cannot go back to the app, such as an OIDC
request with no `redirect_uri` or a SAML request with no ACS URL.

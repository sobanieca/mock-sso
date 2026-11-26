# samlLaunch - the form on the SAML tab of the setup page that starts an IdP-initiated sign-in

```js
samlLaunch({ nameIdFormats: info.saml.nameIdFormats })
```

| Prop            | Values        | Notes                                 |
| --------------- | ------------- | ------------------------------------- |
| `nameIdFormats` | array of URNs | the choices of the NameID format list |

Fields: ACS URL (required), audience, RelayState and NameID format. Start sign-in goes to
`/saml/idp-initiated` of this origin with the filled-in values (`lib/launch.js`), so the login page
shows the users of this address. The last values are kept in localStorage as
`mocksso.launch.saml`.

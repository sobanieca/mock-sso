# responseEditor - the response of a sign-in, edited by hand before it goes back to the app

```js
responseEditor({
  draft, // the `draft` of POST /api/logins/<id> with draft: true
  app, // the app the sign-in is for, shown under the title
  onSend: async (response) => deliver(await post({ response })),
  onBack: () => draft.set(null),
})
```

| Prop     | Values             | Notes                                                       |
| -------- | ------------------ | ----------------------------------------------------------- |
| `draft`  | object             | `protocol` picks the fields; read once, at setup            |
| `app`    | string             | the client ID or the service provider                       |
| `onSend` | `async (response)` | a rejected promise shows `error.body.message` over the form |
| `onBack` | `() => void`       | Back, to pick another user                                  |

SAML (`{ protocol: 'saml', action, relayState, xml, signAssertion, signResponse }`): the address
the form is posted to, the `RelayState` (left out when empty), the unsigned response XML in a
`codeEditor`, and whether the server signs the assertion and the response. `onSend` gets the same
fields.

OIDC (`{ protocol: 'oidc', redirectUri, responseMode, params, token? }`): the redirect URI, the
response mode, the redirect parameters as JSON, and with a code the status and the JSON body the
token endpoint answers. `onSend` gets the same shape with `params` and `token.body` parsed;
the JSON editors only let a JSON object through.

Ctrl+Enter (or Cmd+Enter) sends from any field; the hint is left out on a touch screen. Below
40rem the code editors show at most 10 rows, so the page around them stays easy to scroll.

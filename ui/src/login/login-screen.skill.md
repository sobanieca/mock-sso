# loginScreen - the screen at `/login?request=<id>`: pick who signs in to the app that started the sign-in

```js
loginScreen(requestId)
```

| Argument    | Values | Notes                           |
| ----------- | ------ | ------------------------------- |
| `requestId` | string | the `request` query of `/login` |

Loads `GET /api/logins/<id>`. The user its `loginHint` names (by email or `sub`) is selected, else
the last used user. A 404 shows "This sign-in has expired". A `finished` sign-in (an
error that goes back with `form_post`) is delivered at once. Picking a user marks it last used,
posts `{ user }` to `/api/logins/<id>` and follows the answer with `deliver` (`lib/delivery.js`):
a redirect, or a form post for SAML and `form_post`. Cancel posts `{ cancel: true }`; Error opens `errorDialog` and posts `{ error: { code, message } }`.

The checkbox "Edit the response before it is sent" (`R`, kept in localStorage as
`mocksso.login.editResponse`) adds `draft: true` to a user or an error. The answer `{ draft }`
replaces the card with `responseEditor` in a wider column; Send posts `{ response }` and delivers
the answer, Back returns to the users.
Keys are handled by `userPicker`; the hint line under the card lists them, and is left out on a
touch screen (`hover: none`). Below 26rem the footer buttons are small, so they stay on one row.

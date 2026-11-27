# settingRow - a value to paste into an app: a read-only field that fills the row, and its copy button (left out on a plain http origin, where the browser has no clipboard)

```js
settingRow({ label: 'Issuer', value: info.oidc.issuer, help: 'Most libraries need only this.' })
```

| Prop    | Values | Notes                                                              |
| ------- | ------ | ------------------------------------------------------------------ |
| `label` | string | the visible label, and the copy button names itself `Copy <label>` |
| `value` | string | the text shown and copied                                          |
| `help`  | string | optional hint under the field                                      |

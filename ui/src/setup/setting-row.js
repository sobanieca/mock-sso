import { component } from 'imp'
import { textField } from 'imp/std/inputs'
import { canCopy } from '../lib/clipboard.js'

// One value to paste into the app: a read-only field with its copy button,
// where the page can reach the clipboard.
export const settingRow = component('mock-sso-setting-row', {
  styles: ':host { display: block; }',
  setup: (_self, { label, value, help }) =>
    textField({ value, label, help, readonly: true, copy: canCopy() }),
})

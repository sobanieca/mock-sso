import { component } from 'imp'
import { div } from 'imp/html'
import { copyButton } from 'imp/std'
import { textField } from 'imp/std/inputs'
import { canCopy } from '../lib/clipboard.js'

// One value to paste into the app: a read-only field that fills the row, and
// its copy button where the page can reach the clipboard.
export const settingRow = component('mock-sso-setting-row', {
  styles: `
    :host { display: block; }
    .row {
      display: grid;
      grid-template-columns: minmax(0, 1fr);
      grid-auto-flow: column;
      grid-auto-columns: auto;
      align-items: end;
      gap: var(--imp-space-2, 8px);
    }
    .row > :first-child { display: block; min-inline-size: 0; }
  `,
  setup: (_self, { label, value, help }) =>
    div(
      { class: 'row' },
      textField({ value, label, help, readonly: true }),
      canCopy() && copyButton({ value, label: `Copy ${label}` }),
    ),
})

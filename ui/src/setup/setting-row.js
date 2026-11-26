import { component } from 'imp'
import { div } from 'imp/html'
import { copyButton } from 'imp/std'
import { textField } from 'imp/std/inputs'

// One value to paste into the app: a read-only field that fills the row, and
// its copy button.
export const settingRow = component('mock-sso-setting-row', {
  styles: `
    :host { display: block; }
    .row {
      display: grid;
      grid-template-columns: minmax(0, 1fr) auto;
      align-items: end;
      gap: var(--imp-space-2, 8px);
    }
    .row > :first-child { display: block; min-inline-size: 0; }
  `,
  setup: (_self, { label, value, help }) =>
    div(
      { class: 'row' },
      textField({ value, label, help, readonly: true }),
      copyButton({ value, label: `Copy ${label}` }),
    ),
})

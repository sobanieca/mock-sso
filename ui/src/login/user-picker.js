import { component } from 'imp'
import { li, span, ul } from 'imp/html'
import { computed } from 'imp/state'
import { avatar, tag } from 'imp/std/display'

const optionId = (user) => `user-${user.id}`

// Moves the active row and keeps it in view.
const move = (self, delta) => {
  const all = self.users.get()
  if (!all.length) return
  const index = all.findIndex((user) => user.id === self.active.get())
  const next =
    delta === 'first'
      ? 0
      : delta === 'last'
        ? all.length - 1
        : Math.min(all.length - 1, Math.max(0, (index < 0 ? 0 : index) + delta))
  self.active.set(all[next].id)
  self.list
    .querySelector(`#${CSS.escape(optionId(all[next]))}`)
    ?.scrollIntoView({ block: 'nearest' })
}

const activeUser = (self) => self.users.get().find((user) => user.id === self.active.get())

const onKey = (self, actions) => (event) => {
  if (event.ctrlKey || event.metaKey || event.altKey) return
  const key = event.key
  const handled = () => event.preventDefault()
  if (key === 'ArrowDown' || key === 'j') return handled(move(self, 1))
  if (key === 'ArrowUp' || key === 'k') return handled(move(self, -1))
  if (key === 'Home') return handled(move(self, 'first'))
  if (key === 'End') return handled(move(self, 'last'))
  if (key === 'Enter' || key === ' ') {
    const user = activeUser(self)
    if (user) actions.onPick(user)
    return handled()
  }
  if (/^[1-9]$/.test(key)) {
    const user = self.users.get()[Number(key) - 1]
    if (user) actions.onPick(user)
    return handled()
  }
  if (key === 'e' || key === 'E') {
    const user = activeUser(self)
    if (user) actions.onEdit?.(user)
    return handled()
  }
  if (key === 'n' || key === 'N') return handled(actions.onNew?.())
  if (key === 'x' || key === 'X') return handled(actions.onError())
  if (key === 'r' || key === 'R') return handled(actions.onToggleEditResponse())
  if (key === 'Escape') return handled(actions.onCancel())
}

// The users as a listbox: click or Enter signs in, the keys of the hint line
// move, edit and add.
export const userPicker = component('mock-sso-user-picker', {
  styles: `
    :host { display: block; }
    ul {
      list-style: none;
      margin: 0;
      padding: var(--imp-space-1, 4px);
      display: grid;
      gap: var(--imp-space-1, 4px);
      max-block-size: min(60dvb, 28rem);
      overflow-y: auto;
      border-radius: var(--imp-radius-container, 12px);
      outline: none;
    }
    ul:focus-visible {
      outline: var(--imp-focus-ring-width, 2px) solid var(--imp-color-primary, #4338ca);
      outline-offset: 2px;
    }
    li {
      display: grid;
      grid-template-columns: auto 1fr auto auto;
      align-items: center;
      gap: var(--imp-space-3, 12px);
      padding-block: var(--imp-space-2, 8px);
      padding-inline: var(--imp-space-3, 12px);
      border-radius: var(--imp-radius-item, 8px);
      border: var(--imp-border-width, 1px) solid transparent;
      cursor: pointer;
      color: var(--imp-color-text, #17182b);
      transition: background-color var(--imp-duration-fast, 120ms);
    }
    li.active {
      background-color: var(--imp-color-surface-hover, #e4e6f8);
      border-color: var(--imp-color-border, #d4d6ee);
    }
    .who { display: grid; min-inline-size: 0; }
    .name, .email { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .name { font-weight: var(--imp-font-weight-bold, 600); }
    .email { color: var(--imp-color-secondary, #4f5372); font-size: var(--imp-font-size-sm, 0.875rem); }
    .key {
      font-family: var(--imp-font-family-mono, monospace);
      font-size: var(--imp-font-size-sm, 0.875rem);
      color: var(--imp-color-secondary, #4f5372);
      min-inline-size: 1.25em;
      text-align: center;
    }
    @media (prefers-reduced-motion: reduce) { li { transition: none; } }
    @media (forced-colors: active) { li.active { border-color: Highlight; } }
  `,
  setup: (self, { users, active, lastUsedId, ...actions }) => {
    self.users = users
    self.active = active
    const position = (user) => users.get().findIndex((item) => item.id === user.id)
    self.list = ul(
      {
        role: 'listbox',
        tabindex: 0,
        'aria-label': 'Users',
        'aria-activedescendant': computed([active], (id) => (id ? `user-${id}` : null)),
        events: { keydown: onKey(self, actions) },
      },
      users.each(
        (user) =>
          li(
            {
              id: optionId(user),
              role: 'option',
              class: computed([active], (id) => ({ active: id === user.id })),
              'aria-selected': computed([active], (id) => String(id === user.id)),
              events: {
                click: () => actions.onPick(user),
                mousemove: () => active.get() !== user.id && active.set(user.id),
              },
            },
            avatar({ name: user.name || user.email, color: 'auto', decorative: true }),
            span(
              { class: 'who' },
              span({ class: 'name' }, user.name || user.email),
              user.name ? span({ class: 'email' }, user.email) : null,
            ),
            lastUsedId === user.id ? tag({ size: 'sm', color: 'green' }, 'Last used') : span(),
            span(
              { class: 'key', 'aria-hidden': 'true' },
              position(user) < 9 ? String(position(user) + 1) : '',
            ),
          ),
        (user) => `${user.id}-${position(user)}`,
      ),
    )
    return self.list
  },
  onMount: (self) => self.list.focus(),
})

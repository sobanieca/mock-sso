import { component, delay } from 'imp'
import { div, span } from 'imp/html'
import { HttpError, useHttpClient } from 'imp/http'
import { luTriangleExclamationPoint, luUserPlus } from 'imp/icons'
import { computed, initState, useState } from 'imp/state'
import { button, heading, icon, link, text } from 'imp/std'
import { card, tag } from 'imp/std/display'
import { loader } from 'imp/std/feedback'
import { checkbox } from 'imp/std/inputs'
import { flex, stack } from 'imp/std/layout'
import { app } from '../app-map.js'
import { deliver } from '../lib/delivery.js'
import { emptyUser, hintedUser, lastUsed, saveUser, sortUsers, toPayload } from '../lib/users.js'
import { userDialog } from '../users/user-dialog.js'
import { errorDialog } from './error-dialog.js'
import { responseEditor } from './response-editor.js'
import { userPicker } from './user-picker.js'

const PROTOCOLS = { oidc: 'OpenID Connect', saml: 'SAML 2.0' }

const frame = (...content) => div({ class: 'column' }, ...content)

const expired = (message) =>
  card(
    stack(
      { gap: 3 },
      heading({ level: 1 }, 'This sign-in has expired'),
      text({ tone: 'secondary' }, message),
      text(link({ href: app.href() }, 'Open the setup')),
    ),
  )

const touchOnly = () => matchMedia('(hover: none)').matches

const footerButtonSize = () => (matchMedia('(max-width: 26rem)').matches ? 'sm' : 'md')

const hints = (locked) =>
  text(
    { tone: 'secondary', size: 'sm', align: 'center' },
    locked
      ? '↑↓ move · Enter sign in · 1–9 pick · X error · R edit response · Esc cancel'
      : '↑↓ move · Enter sign in · 1–9 pick · E edit · N new · X error · R edit response · Esc cancel',
  )

export const loginScreen = component('mock-sso-login-screen', {
  styles: `
    :host {
      display: grid;
      grid-template-columns: minmax(0, 1fr);
      justify-items: center;
    }
    .column { inline-size: 26rem; max-inline-size: 100%; }
    .column.wide { inline-size: 60rem; }
  `,
  loading: () => loader({ label: 'Loading' }),
  setup: async (self, requestId) => {
    const api = useHttpClient(self, 'mocksso.api')
    const users = useState(self, 'mocksso.users')
    const { locked, file, lastUsed: lastEmail } = useState(self, 'mocksso.info').get().users
    const open = initState(self, 'mocksso.login.dialogOpen', false)
    const editing = initState(self, 'mocksso.login.editing', null)
    const busy = initState(self, 'mocksso.login.busy', false)
    const errorOpen = initState(self, 'mocksso.login.errorOpen', false)
    const editResponse = initState(self, 'mocksso.login.editResponse', false, { persist: true })
    const draft = initState(self, 'mocksso.login.draft', null)
    let login
    try {
      login = await api.get(`/api/logins/${encodeURIComponent(requestId ?? '')}`, { silent: true })
    } catch (error) {
      if (error instanceof HttpError && error.status === 404) {
        return frame(expired(error.body?.message))
      }
      throw error
    }
    if (login.protocol === 'finished') {
      deliver(login.delivery)
      return frame(loader({ label: 'Loading' }))
    }

    const sorted = computed([users], (all) => sortUsers(all, lastEmail))
    const recent = lastUsed(users.get(), lastEmail)
    const first = hintedUser(users.get(), login.loginHint) ?? recent ?? sorted.get()[0]
    const active = initState(self, 'mocksso.login.active', first?.id ?? null)

    const loginUrl = `/api/logins/${login.id}`
    const finish = async (body) => {
      if (busy.get()) return
      busy.set(true)
      try {
        const editing = editResponse.get() && !body.cancel
        const answer = await api.post(loginUrl, { body: editing ? { ...body, draft: true } : body })
        if (!answer.draft) return deliver(answer)
        busy.set(false)
        draft.set(answer.draft)
      } catch (error) {
        busy.set(false)
        throw error
      }
    }
    const send = async (response) =>
      deliver(await api.post(loginUrl, { body: { response }, silent: true }))
    const pick = (user) => finish({ user: toPayload(user) })
    const cancel = () => finish({ cancel: true })
    const edit = (user) => {
      editing.set(user)
      open.set(true)
    }
    const picker = userPicker({
      users: sorted,
      active,
      lastUsedId: recent?.id,
      onPick: pick,
      onEdit: locked ? null : edit,
      onNew: locked ? null : () => edit(emptyUser()),
      onCancel: cancel,
      onError: () => errorOpen.set(true),
      onToggleEditResponse: () => editResponse.set((on) => !on),
    })
    open.watch(self, (isOpen) => !isOpen && picker.focus())
    errorOpen.watch(self, (isOpen) => !isOpen && picker.focus())
    draft.watch(self, (shown) => !shown && delay(self, 0, () => picker.focus()))

    const body = computed([sorted], (all) => all.length > 0)
    return div(
      { class: computed([draft], (shown) => ({ column: true, wide: Boolean(shown) })) },
      draft.view((shown) =>
        shown
          ? responseEditor({
              draft: shown,
              app: login.app,
              onSend: send,
              onBack: () => draft.set(null),
            })
          : null,
      ),
      div(
        { hidden: computed([draft], Boolean) },
        stack(
          { gap: 3 },
          card(
            {
              header: stack(
                { gap: 1 },
                flex(
                  { horizontalAlign: 'justify', verticalAlign: 'center', wrap: true, gap: 2 },
                  heading({ level: 1 }, 'Sign in'),
                  tag({ size: 'sm', color: 'indigo' }, PROTOCOLS[login.protocol]),
                ),
                text(
                  { tone: 'secondary' },
                  'to ',
                  text({ inline: true, weight: 'bold' }, login.app),
                ),
              ),
              footer: flex(
                { horizontalAlign: 'justify', verticalAlign: 'center', wrap: true, gap: 1 },
                locked
                  ? span()
                  : button(
                      {
                        variant: 'ghost',
                        size: footerButtonSize(),
                        events: { click: () => edit(emptyUser()) },
                      },
                      icon(luUserPlus, { size: 'sm' }),
                      'New user',
                    ),
                flex(
                  { gap: 1 },
                  button(
                    {
                      variant: 'ghost',
                      size: footerButtonSize(),
                      events: { click: () => errorOpen.set(true) },
                    },
                    icon(luTriangleExclamationPoint, { size: 'sm' }),
                    'Error',
                  ),
                  button(
                    {
                      variant: 'ghost',
                      size: footerButtonSize(),
                      loading: busy,
                      events: { click: cancel },
                    },
                    'Cancel',
                  ),
                ),
              ),
            },
            stack(
              { gap: 2 },
              picker,
              body.view((hasUsers) =>
                hasUsers
                  ? null
                  : text(
                      { tone: 'secondary', align: 'center' },
                      locked
                        ? `No users in ${file}.`
                        : 'No users yet. Add one with New user, or press N.',
                    ),
              ),
              checkbox({
                value: editResponse,
                label: 'Edit the response before it is sent',
                help: 'Shows the SAML response or the OIDC parameters and token response to change by hand.',
              }),
            ),
          ),
          touchOnly() ? null : hints(locked),
          userDialog({
            open,
            editing,
            onSave: (user) => {
              users.set((all) => saveUser(all, user))
              active.set(user.id)
            },
          }),
          errorDialog({
            open: errorOpen,
            protocol: login.protocol,
            onSubmit: (error) => finish({ error }),
          }),
        ),
      ),
    )
  },
})

import { component } from 'imp'
import { luDownload, luPencil, luTrash2, luUserPlus, luUsers } from 'imp/icons'
import { computed, initState, useState } from 'imp/state'
import { button, copyButton, heading, icon, text } from 'imp/std'
import { list } from 'imp/std/data'
import { flex, stack } from 'imp/std/layout'
import {
  displayName,
  emptyUser,
  lastUsed,
  removeUser,
  saveUser,
  sortUsers,
  toUsersFile,
} from '../lib/users.js'
import { canCopy } from '../lib/clipboard.js'
import { downloadText } from '../lib/download.js'
import { userDialog } from './user-dialog.js'

const whereUsersLive = ({ file, locked }) =>
  locked
    ? `mock-sso reads the users from ${file}. They are locked: mock-sso was started with --lock.`
    : `mock-sso keeps the users in ${file}: every browser, private window and tunnel sees this list, also after a restart.`

const describe = (user) => {
  const count = user.attributes.filter((attribute) => attribute.name.trim()).length
  const attributes = count === 1 ? '1 attribute' : `${count} attributes`
  return `${user.email} · ${count ? attributes : 'no attributes'}`
}

export const usersScreen = component('mock-sso-users-screen', {
  styles: ':host { display: block; max-inline-size: 60rem; }',
  setup: (self) => {
    const users = useState(self, 'mocksso.users')
    const { locked, ...stored } = useState(self, 'mocksso.info').get().users
    const open = initState(self, 'mocksso.users.dialogOpen', false)
    const editing = initState(self, 'mocksso.users.editing', null)
    const edit = (user) => {
      editing.set(user)
      open.set(true)
    }
    const items = computed([users], (all) => {
      const recent = lastUsed(all, stored.lastUsed)
      return sortUsers(all, stored.lastUsed).map((user) => ({
        id: user.id,
        title: displayName(user),
        description: describe(user),
        name: displayName(user),
        tag: user.id === recent?.id ? { text: 'Last used', color: 'green' } : undefined,
      }))
    })
    const find = (id) => users.get().find((user) => user.id === id)
    const remove = (id) => {
      const user = find(id)
      if (user && confirm(`Remove ${displayName(user)}?`)) users.set((all) => removeUser(all, id))
    }
    const editButtons = (item) =>
      flex(
        { joined: true },
        button(
          {
            size: 'sm',
            square: true,
            label: `Edit ${item.title}`,
            events: { click: () => edit(find(item.id)) },
          },
          icon(luPencil, { size: 'sm' }),
        ),
        button(
          {
            size: 'sm',
            square: true,
            label: `Remove ${item.title}`,
            events: { click: () => remove(item.id) },
          },
          icon(luTrash2, { size: 'sm' }),
        ),
      )
    return stack(
      { gap: 5 },
      stack(
        { gap: 2 },
        flex(
          { horizontalAlign: 'justify', verticalAlign: 'center', wrap: true },
          heading({ level: 1 }, 'Users'),
          flex(
            { gap: 2 },
            canCopy()
              && copyButton(
                {
                  value: computed([users], toUsersFile),
                  variant: 'ghost',
                  label: 'Copy the users as a --users file',
                },
                'Copy as JSON',
              ),
            button(
              {
                variant: 'ghost',
                label: 'Download the users as a --users file',
                events: {
                  click: () => downloadText('mock-sso-users.json', toUsersFile(users.get())),
                },
              },
              icon(luDownload, { size: 'sm' }),
              'Download',
            ),
            locked
              ? null
              : button(
                  { variant: 'primary', events: { click: () => edit(emptyUser()) } },
                  icon(luUserPlus, { size: 'sm' }),
                  'Add user',
                ),
          ),
        ),
        text({ tone: 'secondary' }, whereUsersLive({ locked, ...stored })),
      ),
      list({
        label: 'Users',
        items,
        empty: {
          icon: luUsers,
          title: 'No users yet',
          description: locked
            ? `There are none in ${stored.file}.`
            : 'Add the users you want to sign in as.',
        },
        ...(locked
          ? {}
          : { actions: editButtons, events: { select: (event) => edit(find(event.detail.id)) } }),
      }),
      userDialog({ open, editing, onSave: (user) => users.set((all) => saveUser(all, user)) }),
    )
  },
})

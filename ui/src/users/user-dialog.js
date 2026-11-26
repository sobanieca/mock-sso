import { component, delay } from 'imp'
import { luPlus, luTrash2 } from 'imp/icons'
import { computed, useState } from 'imp/state'
import { button, icon, text } from 'imp/std'
import { form, textField } from 'imp/std/inputs'
import { dialog, flex, stack } from 'imp/std/layout'

const EMAIL = /^[^\s@]+@[^\s@]+$/

// The rows of attributes, inside the form: one name and one value per row.
const attributeRows = component('mock-sso-attribute-rows', {
  setup: (self) => {
    const values = useState(self, 'imp.form')
    const indexes = computed([values], (all) => (all?.attributes ?? []).map((_, index) => index))
    const add = () =>
      values.set((all) => ({ ...all, attributes: [...all.attributes, { name: '', value: '' }] }))
    const remove = (index) =>
      values.set((all) => ({
        ...all,
        attributes: all.attributes.filter((_, position) => position !== index),
      }))
    return stack(
      { gap: 3 },
      text({ weight: 'bold' }, 'Attributes'),
      text(
        { tone: 'secondary', size: 'sm' },
        'Extra OIDC claims and SAML attributes. A JSON array such as ["admins","devs"] gives several values.',
      ),
      stack(
        { gap: 2 },
        indexes.each((index) =>
          flex(
            { gap: 2, verticalAlign: 'top' },
            textField({
              field: `attributes.${index}.name`,
              ariaLabel: `Name of attribute ${index + 1}`,
              placeholder: 'groups',
              validate: (value, { values: all }) => {
                const name = (value ?? '').trim()
                if (!name) return all.attributes[index]?.value?.trim() ? 'Name it' : null
                const same = all.attributes.filter((item) => item.name.trim() === name)
                return same.length > 1 ? 'Used twice' : null
              },
            }),
            textField({
              field: `attributes.${index}.value`,
              ariaLabel: `Value of attribute ${index + 1}`,
              placeholder: '["admins"]',
            }),
            button(
              {
                variant: 'ghost',
                square: true,
                label: `Remove attribute ${index + 1}`,
                events: { click: () => remove(index) },
              },
              icon(luTrash2, { size: 'sm' }),
            ),
          ),
        ),
      ),
      flex(
        button(
          { size: 'sm', events: { click: add } },
          icon(luPlus, { size: 'sm' }),
          'Add attribute',
        ),
      ),
    )
  },
})

// Adds or edits a user. `open` is the writable state of the dialog and
// `editing` holds the user it shows (a new user has an id and no email yet).
export const userDialog = component('mock-sso-user-dialog', {
  setup: (self, { open, editing, onSave }) =>
    dialog({
      title: computed([editing], (user) =>
        user?.email ? `Edit ${user.name || user.email}` : 'New user',
      ),
      open,
      content: () => {
        const user = editing.get()
        const email = textField({
          field: 'email',
          label: 'Email',
          type: 'email',
          required: true,
          validate: (value) => (EMAIL.test((value ?? '').trim()) ? null : 'Enter an email address'),
        })
        delay(self, 50, () => email.focus())
        return form(
          {
            initialValues: {
              email: user.email,
              name: user.name,
              sub: user.sub,
              attributes: user.attributes,
            },
            onSubmit: (values) => {
              onSave({ ...user, ...values })
              open.set(false)
            },
          },
          email,
          textField({ field: 'name', label: 'Name', placeholder: 'Ada Lovelace' }),
          textField({
            field: 'sub',
            label: 'Subject (sub)',
            placeholder: 'The email',
            help: 'The stable ID of the user, and the persistent SAML NameID.',
          }),
          attributeRows(),
          flex(
            { horizontalAlign: 'end', gap: 2 },
            button({ variant: 'ghost', events: { click: () => open.set(false) } }, 'Cancel'),
            button({ variant: 'primary', submit: true }, 'Save'),
          ),
        )
      },
    }),
})

import { expect, test } from 'imp/test'
import {
  formatAttributeValue,
  fromFile,
  hintedUser,
  lastUsed,
  newId,
  parseAttributeValue,
  sortUsers,
  toPayload,
  toUsersFile,
} from '../src/lib/users.js'

const user = (email, name, extra = {}) => ({
  id: email,
  email,
  name,
  sub: '',
  attributes: [],
  ...extra,
})

test('keeps JSON arrays and objects, and text as text', () => {
  expect(parseAttributeValue('["admins","devs"]')).toEqual(['admins', 'devs'])
  expect(parseAttributeValue('{"a":1}')).toEqual({ a: 1 })
  expect(parseAttributeValue(' R&D ')).toEqual('R&D')
  expect(parseAttributeValue('[not json')).toEqual('[not json')
  expect(formatAttributeValue(['a'])).toEqual('["a"]')
  expect(formatAttributeValue('a')).toEqual('a')
})

test('turns a user of the file into a user of the list and back', () => {
  const listed = fromFile({
    email: 'ada@example.com',
    name: 'Ada',
    sub: 'ada@example.com',
    attributes: { groups: ['admins'], level: 3 },
  })
  expect(listed.sub).toEqual('')
  expect(listed.attributes).toEqual([
    { name: 'groups', value: '["admins"]' },
    { name: 'level', value: '3' },
  ])
  expect(toPayload(listed)).toEqual({
    email: 'ada@example.com',
    name: 'Ada',
    sub: undefined,
    attributes: { groups: ['admins'], level: '3' },
  })
  expect(newId()).not.toEqual(newId())
})

test('puts the last used user first, then the order of the file', () => {
  const users = [user('b@x.io', 'Bea'), user('a@x.io', 'Ann'), user('c@x.io', 'Cy')]
  expect(sortUsers(users, null).map((item) => item.name)).toEqual(['Bea', 'Ann', 'Cy'])
  expect(sortUsers(users, 'C@x.io').map((item) => item.name)).toEqual(['Cy', 'Bea', 'Ann'])
  expect(lastUsed(users, 'c@x.io').email).toEqual('c@x.io')
  expect(lastUsed(users, 'gone@x.io')).toEqual(null)
  expect(lastUsed(users, null)).toEqual(null)
})

test('writes a --users file', () => {
  const file = JSON.parse(toUsersFile([user('a@x.io', 'Ann', { sub: 'ann' })]))
  expect(file).toEqual([{ email: 'a@x.io', name: 'Ann', sub: 'ann' }])
})

test('finds the user of a login hint by email or sub', () => {
  const users = [
    user('ada@example.com', 'Ada'),
    user('alan@example.com', 'Alan', { sub: 'alan-1' }),
  ]
  expect(hintedUser(users, ' ADA@example.com ')?.name).toEqual('Ada')
  expect(hintedUser(users, 'alan-1')?.name).toEqual('Alan')
  expect(hintedUser(users, 'grace@example.com')).toEqual(null)
  expect(hintedUser(users, undefined)).toEqual(null)
})

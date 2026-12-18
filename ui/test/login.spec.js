import { expect, test } from 'imp/test'

const optionNames = (page) =>
  page.$$eval('[role="option"] .name', (nodes) => nodes.map((node) => node.textContent))

const waitForOptions = async (page, count) => {
  for (let attempt = 0; attempt < 50; attempt += 1) {
    if ((await optionNames(page)).length === count) return
    await new Promise((resolve) => setTimeout(resolve, 100))
  }
}

const waitForListFocus = (page) =>
  page.waitForFunction(() => {
    let active = document.activeElement
    while (active?.shadowRoot?.activeElement) active = active.shadowRoot.activeElement
    return active?.getAttribute('role') === 'listbox'
  })

const waitForUrl = (page, part) =>
  page.waitForFunction((text) => location.href.includes(text), {}, part)

const openLogin = async (page, baseUrl, id = 'r1') => {
  await page.goto(`${baseUrl}/login?request=${id}`)
  await page.waitForSelector('[role="listbox"]')
  await waitForListFocus(page)
}

test('signs in as a seeded user with Enter', async ({ page, baseUrl }) => {
  await openLogin(page, baseUrl)
  expect(await optionNames(page)).toEqual(['Ada Lovelace'])
  await page.keyboard.press('Enter')
  await waitForUrl(page, '/signed-out?')
  expect(page.url()).toContain('email=ada.lovelace%40example.com')
  expect(page.url()).toContain(encodeURIComponent('["admins"]'))
})

test('adds a user with N and keeps the last used one first', async ({ page, baseUrl }) => {
  await openLogin(page, baseUrl)
  await page.keyboard.press('n')
  await page.waitForSelector('input[type="email"]')
  await new Promise((resolve) => setTimeout(resolve, 100))
  await page.keyboard.type('grace.hopper@example.com')
  await page.keyboard.press('Tab')
  await page.keyboard.type('Grace Hopper')
  await page.keyboard.press('Enter')
  await waitForOptions(page, 2)
  expect(await optionNames(page)).toEqual(['Ada Lovelace', 'Grace Hopper'])
  await waitForListFocus(page)
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('Enter')
  await waitForUrl(page, 'grace.hopper')
  await openLogin(page, baseUrl, 'r2')
  expect(await optionNames(page)).toEqual(['Grace Hopper', 'Ada Lovelace'])
  await expect(page).toHaveAccessibleControls()
})

test('picks a user by number and cancels with Escape', async ({ page, baseUrl }) => {
  await openLogin(page, baseUrl, 'r3')
  await page.keyboard.press('2')
  await waitForUrl(page, 'ada.lovelace')
  await openLogin(page, baseUrl, 'r4')
  await page.keyboard.press('Escape')
  await waitForUrl(page, 'cancelled=1')
})

test('returns the error chosen with X', async ({ page, baseUrl }) => {
  await openLogin(page, baseUrl, 'r5')
  await page.keyboard.press('x')
  await page.waitForSelector('textarea')
  await new Promise((resolve) => setTimeout(resolve, 100))
  await page.keyboard.press('Tab')
  await page.keyboard.type('Account locked')
  const buttons = await page.$$('button')
  for (const control of buttons) {
    if ((await control.evaluate((node) => node.textContent.trim())) === 'Return error') {
      await control.click()
      break
    }
  }
  await waitForUrl(page, 'error=access_denied')
  expect(page.url()).toContain('message=Account%20locked')
})

const clickButton = async (page, label) => {
  for (const control of await page.$$('button')) {
    if ((await control.evaluate((node) => node.textContent.trim())) === label) {
      await control.click()
      return
    }
  }
  throw new Error(`No button ${label}`)
}

test('edits the response before it is sent with R', async ({ page, baseUrl }) => {
  await openLogin(page, baseUrl, 'r6')
  await page.keyboard.press('r')
  await page.keyboard.press('Enter')
  const status = await page.waitForSelector('input[type="number"]')
  await status.focus()
  await page.keyboard.down('Control')
  await page.keyboard.press('a')
  await page.keyboard.up('Control')
  await page.keyboard.type('503')
  await clickButton(page, 'Send')
  await waitForUrl(page, 'status=503')
  expect(page.url()).toContain('code=mock-code')
  expect(page.url()).toContain('state=s1')
  await openLogin(page, baseUrl, 'r7')
  await page.keyboard.press('r')
  await page.keyboard.press('Enter')
  await waitForUrl(page, 'email=')
})

test('an expired sign-in says so', async ({ page, baseUrl }) => {
  await page.goto(`${baseUrl}/login?request=expired`)
  await page.waitForFunction(() => document.title !== '')
  const heading = await page.waitForSelector('h1')
  expect(await heading.evaluate((node) => node.textContent)).toEqual('This sign-in has expired')
})

test('downloads the users as a --users file', async ({ page, baseUrl }) => {
  await page.goto(`${baseUrl}/users`)
  const download = '::-p-aria(Download the users as a --users file)'
  await page.waitForSelector(download)
  await page.evaluate(() => {
    URL.revokeObjectURL = () => {}
    HTMLAnchorElement.prototype.click = function () {
      window.saved = { name: this.download, href: this.href }
    }
  })
  await page.click(download)
  const saved = await page.evaluate(async () => ({
    name: window.saved.name,
    text: await (await fetch(window.saved.href)).text(),
  }))
  expect(saved.name).toEqual('mock-sso-users.json')
  expect(JSON.parse(saved.text).map((user) => user.email)).toContain('ada.lovelace@example.com')
})

test('joins a copy button to each value of the setup page', async ({ page, baseUrl }) => {
  await page.goto(baseUrl)
  await page.waitForSelector('mock-sso-setting-row')
  const rows = await page.$$('mock-sso-setting-row')
  const copyButtons = await page.$$('mock-sso-setting-row >>> imp-copy-button')
  expect([rows.length > 0, copyButtons.length]).toEqual([true, rows.length])
})

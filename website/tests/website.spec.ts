import { expect, test } from '@playwright/test'
import { createRequire } from 'node:module'
import { CHECKOUT_URL, LAUNCH, PRO, TEAM_SEAT } from '../lib/pro'

declare const axe: typeof import('axe-core')
const require = createRequire(import.meta.url)

// Exercise the production build without contacting checkout, analytics or email services.
test.beforeEach(async ({ page, baseURL }) => {
  await page.route('**/*', (route) =>
    new URL(route.request().url()).origin === baseURL ? route.continue() : route.abort(),
  )
})

for (const width of [320, 768, 1360]) {
  test(`compare free, monthly and yearly plans at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 850 })
    await page.goto('/pro')
    await page.getByRole('link', { name: 'Compare plans' }).click()
    await expect(page.getByText('$0', { exact: true })).toBeVisible()
    const coupon = page.getByText(LAUNCH.code, { exact: true })
    await expect(coupon).toBeVisible()
    const monthly = page.getByRole('radio', { name: 'Monthly' })
    await monthly.press('ArrowRight')
    await expect(page.getByRole('radio', { name: 'Yearly' })).toBeChecked()
    await expect(coupon).toBeHidden()
    await expect(page.getByText('Polar opens on monthly.', { exact: false })).toBeVisible()
    for (const fee of [PRO, TEAM_SEAT]) {
      await expect(page.getByText(`$${fee.yearly}`, { exact: true })).toBeVisible()
      await expect(page.getByText(`$${fee.monthly}`, { exact: true })).toBeHidden()
    }
    const checkout = page.getByRole('link', { name: /Continue to Polar/ })
    await expect(checkout).toHaveAttribute('href', CHECKOUT_URL)
    await checkout.scrollIntoViewIfNeeded()
    await expect(checkout).toBeInViewport()
    const box = await checkout.boundingBox()
    expect(box!.x).toBeGreaterThanOrEqual(0)
    expect(box!.x + box!.width).toBeLessThanOrEqual(width)
    await page.getByText('Monthly', { exact: true }).click()
    await expect(coupon).toBeVisible()
  })
}

test('a blocked clipboard leaves the coupon available to select', async ({ page }) => {
  await page.addInitScript(() => Object.defineProperty(navigator, 'clipboard', { value: undefined }))
  await page.goto('/pro')
  await expect(page.locator('[data-hydrated="true"] #monthly')).toHaveCount(1)
  await page.getByRole('button', { name: 'Copy code' }).click()
  await expect(page.getByText('Select and copy manually')).toBeVisible()
  await expect(page.getByText(LAUNCH.code, { exact: true })).toBeVisible()
})

test('setup never asks for a key or copies one into a prompt', async ({ page }) => {
  await page.goto('/pro/setup')
  await expect(page.locator('main input, main textarea')).toHaveCount(0)
  await expect(page.locator('main')).not.toContainText('RA_PRO-')
  for (const name of ['Claude Code', 'Codex', 'Cursor', 'VS Code']) {
    await page.locator('main summary').filter({ hasText: name }).click()
    const snippet = await page.locator('details[name=client][open] code').innerText()
    expect(snippet).toContain('https://mcp.rustanything.ai/mcp')
    expect(snippet).toContain('PYTHON_ANYTHING_PRO_KEY')
    if (name === 'VS Code') {
      const config = JSON.parse(snippet).mcpServers['python-anything-pro']
      expect(config.type).toBe('http')
      expect(config.headers.Authorization).toBe('Bearer ${PYTHON_ANYTHING_PRO_KEY}')
    }
    if (name === 'Cursor' || name === 'VS Code') expect(() => JSON.parse(snippet)).not.toThrow()
  }
  await expect(page.getByText(/Use python-anything-pro to call crate_lookup/)).toBeVisible()
})

test('seller signup requires a positive acknowledgement and preserves failed submissions', async ({ page }) => {
  const replies = [
    { status: 200, json: {} },
    { status: 503, json: {} },
    { status: 200, json: { ok: true } },
  ]
  let requests = 0
  await page.route('**/api/waitlist', async (route) => {
    expect(route.request().method()).toBe('POST')
    expect(route.request().postDataJSON()).toMatchObject({ list: 'seller', email: 'test@example.org' })
    await route.fulfill(replies[requests++])
  })
  await page.goto('/pro')
  await page.locator('#sell summary').click()
  const submit = page.getByRole('button', { name: 'Join the seller waitlist' })
  await submit.click()
  expect(requests).toBe(0)
  const email = page.getByLabel('Email', { exact: true })
  await email.fill('test@example.org')
  for (let n = 1; n <= 2; n++) {
    await submit.click()
    await expect.poll(() => requests).toBe(n)
    await expect(page.getByRole('alert')).toBeVisible()
    await expect(email).toHaveValue('test@example.org')
  }
  await submit.click()
  await expect(page.getByRole('status')).toContainText('seller waitlist')
  expect(requests).toBe(3)
})

test('desktop and mobile share one theme even when storage is blocked', async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(window, 'localStorage', {
      get() {
        throw new Error('Unavailable')
      },
    })
  })
  await page.goto('/pro')
  await page.getByRole('button', { name: /Theme.*Switch to Light/ }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
  await page.setViewportSize({ width: 390, height: 820 })
  await page.getByRole('button', { name: 'Open menu' }).click()
  await expect(page.getByRole('button', { name: /Theme.*Switch to System/ })).toBeVisible()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
})

test('a manual mobile selection stops following system changes', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('theme', 'system'))
  await page.emulateMedia({ colorScheme: 'light' })
  await page.setViewportSize({ width: 390, height: 820 })
  await page.goto('/pro')
  await page.getByRole('button', { name: 'Open menu' }).click()
  await page.getByRole('button', { name: /Theme.*Switch to Dark/ }).click()
  await page.getByRole('button', { name: /Theme.*Switch to Light/ }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
  await page.keyboard.press('Escape')
  await page.emulateMedia({ colorScheme: 'dark' })
  await page.setViewportSize({ width: 1360, height: 820 })
  await expect(page.getByRole('button', { name: /Theme.*Switch to System/ })).toBeVisible()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
})

test('the menu stays in reach on narrow LTR and RTL pages', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 800 })
  for (const path of ['/', '/ar', '/tr', '/docs/introduction/quick-start']) {
    await page.goto(path)
    await page.evaluate(() => document.fonts.ready)
    await expect(page.locator('header button[aria-expanded]')).toBeInViewport({ ratio: 1 })
  }
})

test('mobile navigation keeps focus and a failed docs search can recover', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 820 })
  await page.goto('/tr')
  await page.locator('header a[href="/pro"]:visible').click()
  const menu = page.getByRole('button', { name: 'Open menu' })
  await menu.click()
  await expect(page.getByRole('dialog')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(menu).toBeFocused()
  await page.route('**/search-index.en.json', (route) => route.fulfill({ status: 503 }), { times: 1 })
  const search = page.getByRole('button', { name: 'Search the docs' })
  await search.click()
  await expect(page.getByRole('alert')).toContainText('unavailable')
  await page.keyboard.press('Escape')
  await expect(search).toBeFocused()
  await search.click()
  await page.getByRole('combobox').fill('pricing')
  await expect(page.getByRole('option').first()).toHaveAttribute('href', '/pro')
})

test('plans and setup are usable without client JavaScript', async ({ browser, baseURL }) => {
  const page = await browser.newPage({ baseURL, javaScriptEnabled: false })
  try {
    await page.goto('/pro')
    await page.getByText('Yearly', { exact: true }).click()
    await expect(page.getByText(LAUNCH.code, { exact: true })).toBeHidden()
    await expect(page.getByText('$190', { exact: true })).toBeVisible()
    await page.locator('#sell summary').click()
    await expect(page.locator('#seller-email')).toBeHidden()
    await page.getByRole('link', { name: 'Set up Pro' }).click()
    await page.locator('main summary').filter({ hasText: 'VS Code' }).click()
    await expect(page.locator('details[open] code')).toContainText('mcpServers')
  } finally {
    await page.close()
  }
})

for (const theme of ['light', 'dark']) {
  test(`accessible buyer pages in ${theme} mode`, async ({ page }) => {
    await page.addInitScript((value) => localStorage.setItem('theme', value), theme)
    for (const path of ['/', '/pro', '/pro/setup', '/verify', '/docs/introduction/quick-start']) {
      await page.goto(path)
      await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
      await expect(page.getByRole('button', { name: 'Search the docs' })).toBeEnabled()
      await page.evaluate(() => document.fonts.ready)
      await page.addScriptTag({ path: require.resolve('axe-core/axe.min.js') })
      const violations = await page.evaluate(async () => {
        const result = await axe.run(document, {
          runOnly: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'],
        })
        return result.violations.map((v) => [v.id, v.nodes.map((n) => n.target)])
      })
      expect(violations, path).toEqual([])
    }
  })
}

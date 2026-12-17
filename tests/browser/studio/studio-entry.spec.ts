import { expect, test } from '@playwright/test'

test('首页和 Playground 提供可直达独立制谱工作台的入口', async ({ page }) => {
  for (const origin of ['/', '/playground/']) {
    await page.goto(origin)
    const link = page.getByRole('link', { name: 'Studio', exact: true })
    await expect(link).toBeVisible()
    await link.click()
    await expect(page).toHaveURL(/\/studio\/$/)
    await expect(page.getByRole('main', { name: '欢迎页' })).toBeVisible()
    await page.getByRole('button', { name: '打开示例 溪边小曲' }).click()
    await expect(page.getByRole('application')).toBeVisible()
  }
})

test('从工作台访问首页和 Playground 时原稿留在原标签页', async ({ page }) => {
  await page.goto('/studio/')
  await page.getByRole('button', { name: '五线谱', exact: true }).click()
  await page.keyboard.press('c')
  for (const home of [true, false]) {
    const popup = page.waitForEvent('popup')
    if (home) await page.getByRole('link', { name: 'Nota Studio' }).click()
    else {
      await page.getByRole('button', { name: '帮助' }).click()
      await page.getByRole('menuitem', { name: 'Playground' }).click()
    }
    const next = await popup
    await expect(next).toHaveURL(home ? /:\d+\/$/ : /\/playground\//)
    await next.close()
    await expect(page.locator('rect[data-layer=staff]')).toHaveCount(1)
    await expect(page.getByRole('img', { name: '未保存' })).toBeVisible()
  }
})

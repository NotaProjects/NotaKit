import { expect, test } from '@playwright/test'

test('首页可切换谱式、编辑谱码、查看试卷并独立出图', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.goto('/')
  const hero = page.getByRole('figure', { name: /茉莉花/ })
  await expect(hero.locator('.screen svg')).toContainText('茉')
  await hero.getByRole('button', { name: '简五对照' }).click()
  for (const layer of ['staff', 'number']) {
    await expect(hero.locator('rect[data-layer=' + layer + ']').first()).toBeVisible()
  }
  const field = page.getByLabel('NotaScript 谱码')
  await field.fill('C4 D4 E4 F4')
  const notes = page.locator('#B .screen rect[data-note]')
  await expect(notes).toHaveCount(4)
  await field.fill('C4 ???')
  await expect(page.getByRole('alert').first()).toContainText('行')
  await expect(notes).toHaveCount(4)
  await field.fill('C4 D4')
  await expect(notes).toHaveCount(2)
  await notes.first().click()
  await page.keyboard.press('e')
  await expect(field).toHaveValue(/E4 D4/)
  await page.getByRole('button', { name: '教师编辑' }).click()
  await expect(page.locator('#C .screen rect.blank-position')).toHaveCount(4)
  await page.getByRole('button', { name: '学生卷面' }).click()
  await expect(page.locator('#C .screen svg')).toContainText('④')
  await expect(page.locator('#C .screen rect.blank-position')).toHaveCount(0)
  await page.getByRole('button', { name: '在浏览器中生成 SVG' }).click()
  await expect.poll(() => page.locator('#D img').evaluate((image: HTMLImageElement) => image.naturalWidth)).toBeGreaterThan(0)
  await page.getByRole('link', { name: '打开 Playground' }).click()
  await page.getByRole('link', { name: '打开编辑器' }).click()
  await expect(page.getByRole('button', { name: '分享与导出' })).toBeEnabled()
})

test('原来的 Playground 场景链接仍能打开对应演示', async ({ page }) => {
  for (const [hash, name] of [['exam', '乐理试卷'], ['floating', '浮动工具栏'], ['headless', '自定义控件'], ['view', 'NotaView']]) {
    await page.goto('/#' + hash)
    await expect(page.getByRole('button', { name, exact: true })).toHaveAttribute('aria-pressed', 'true')
    await expect(page).toHaveURL('/playground/#' + hash)
  }
})

test('首页引擎示例在 Studio 打开完整乐谱，关闭后可以返回欢迎页', async ({ page }) => {
  await page.goto('/')
  await page.getByRole('link', { name: /E\s*引擎/ }).click()
  for (const [name, title] of [['柏树', '柏树 · 第五首'], ['小星星变奏曲', '小星星变奏曲']]) {
    const pending = page.waitForEvent('popup')
    await page.locator('#E').getByRole('link', { name: new RegExp(name) }).click()
    const studio = await pending
    await expect(studio).toHaveTitle(title + ' · Nota Studio')
    if (name === '柏树') await expect(studio.getByRole('contentinfo')).toContainText('33 小节')
    else await expect(studio.getByRole('button', { name: '下一页' })).toBeEnabled()
    await studio.getByRole('button', { name: '返回欢迎页' }).click()
    await expect(studio.getByRole('main', { name: '欢迎页' })).toBeVisible()
    await studio.close()
  }
})

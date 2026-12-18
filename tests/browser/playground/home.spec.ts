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

test('首页提供 Nota Studio 入口和两首完整谱例的直达链接', async ({ page }) => {
  await page.goto('/')
  await expect(page.getByRole('link', { name: '打开 Nota Studio' })).toHaveAttribute('href', 'https://nota.tonyliu.net/')
  for (const [name, id] of [['柏树', 'cypresses-5'], ['小星星变奏曲', 'mozart-k265']]) {
    const link = page.locator('#E').getByRole('link', { name: new RegExp(name) })
    await expect(link).toHaveAttribute('href', 'https://nota.tonyliu.net/#' + id)
  }
})

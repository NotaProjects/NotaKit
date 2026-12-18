import { reopenScore } from '../reopenScore'
import { loadSyntaxSample, switchMode } from '../display'
import { expect, test, type Page } from '@playwright/test'

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
const notes = (page: Page, layer: string) => page.locator('.screen rect[data-layer="' + layer + '"]')
const status = (page: Page) => page.getByRole('status', { name: '选中音符' })

test.beforeEach(async ({ page }) => {
  await page.goto('/playground/#editor')
  await page.getByRole('button', { name: '切换到软键盘' }).click()
  await expect(button(page, '分享与导出')).toBeEnabled()
})

test('从空白谱连续录入，跨视图编辑同一音并撤销', async ({ page }) => {
  await button(page, '新建').click()
  await switchMode(page, '五线谱')
  await page.keyboard.type('nccggaa]g')
  await expect(status(page)).toContainText('第 2 小节 · 第 3 音 · G4')
  await page.keyboard.press('Control+z')
  await expect(notes(page, 'staff')).toHaveCount(6)
  await page.keyboard.press('Control+Shift+z')
  await page.keyboard.press('Escape')
  await switchMode(page, '简五对照')
  await notes(page, 'number').last().click()
  await expect(page.locator('.screen rect.selected')).toHaveCount(2)
  await expect(button(page, '二分音符')).toHaveAttribute('aria-pressed', 'true')
  await button(page, '四分音符').click()
  await notes(page, 'staff').nth(6).click()
  for (const name of ['简谱', '五线谱', '简五对照']) {
    await switchMode(page, name)
    await expect(button(page, '四分音符')).toHaveAttribute('aria-pressed', 'true')
    await expect(status(page)).toContainText('G4')
  }
  await page.keyboard.press('Control+z')
  await expect(button(page, '二分音符')).toHaveAttribute('aria-pressed', 'true')
})

test('缩放后根据调号和五线谱位置落音，拖动产生一次可撤销的改音', async ({ page }) => {
  await button(page, '新建').click()
  await switchMode(page, '五线谱')
  await button(page, '选择谱号').first().click()
  await button(page, '调号').click()
  await button(page,'G 大调').click()
  await button(page,'谱面设置').click()
  await button(page,'放大').click()
  await button(page,'返回录入').click()
  const lines = page.locator('.screen line[stroke-width="1"]')
  const top = (await lines.first().boundingBox())!
  await page.mouse.click(top.x + top.width * 0.72, top.y)
  await expect(notes(page, 'staff')).toHaveCount(0)
  await button(page, '连续录入').click()
  await page.mouse.click(top.x + top.width * 0.72, top.y)
  await expect(status(page)).toContainText('F♯5')
  const target = (await notes(page, 'staff').first().boundingBox())!
  const bottom = (await lines.nth(4).boundingBox())!
  const x = target.x + target.width / 2
  await page.mouse.move(x, top.y)
  await page.mouse.down()
  await page.mouse.move(x, bottom.y, { steps: 8 })
  const preview = page.locator('.screen .pitch-preview')
  await expect(preview).toBeVisible()
  // 预览落在下边线，原谱的命中框和音高保持到松手。
  const inkY = await preview.evaluate((canvas: HTMLCanvasElement) => {
    const { width, height } = canvas
    const pixels = canvas.getContext('2d')!.getImageData(0, 0, width, height).data
    const box = canvas.getBoundingClientRect()
    let sum = 0, count = 0
    for (let i = 3; i < pixels.length; i += 4) {
      if (pixels[i] <= 128) continue
      sum += Math.floor(i / (4 * width)) + .5
      count++
    }
    return box.y + box.height * sum / count / height
  })
  expect(Math.abs(inkY - bottom.y)).toBeLessThan(2)
  expect(await notes(page, 'staff').first().boundingBox()).toEqual(target)
  await expect(status(page)).toContainText('F♯5')
  await page.mouse.up()
  await expect(preview).toBeHidden()
  await expect(status(page)).toContainText('E4')
  await page.keyboard.press('Control+z')
  await expect(status(page)).toContainText('F♯5')
})

test('乐谱重新打开，歌词输入和组字不触发制谱快捷键', async ({ page }) => {
  await loadSyntaxSample(page, '和弦与双段歌词')
  await reopenScore(page)
  await notes(page, 'staff').nth(5).click()
  await expect(status(page)).toContainText('A4 + C5')
  await button(page, '符号').click()
  await button(page, '歌词').click()
  await expect(page.getByLabel('第1段')).toHaveValue('晶')
  const field = page.getByLabel('第2段')
  await expect(field).toHaveValue('星')
  await field.selectText()
  await field.pressSequentially('n5c')
  await expect(field).toHaveValue('n5c')
  await expect(notes(page, 'staff')).toHaveCount(7)
  await notes(page, 'staff').nth(5).click()
  await page.keyboard.press('n')
  await page.getByRole('application').dispatchEvent('keydown', { key: 'b', isComposing: true })
  await expect(notes(page, 'staff')).toHaveCount(7)
  await page.keyboard.press('Control+z')
  await expect(field).toHaveValue('n5')
})

test('简五对照两层用相同的首调数字键，方括号切换时值', async ({ page }) => {
  await loadSyntaxSample(page, '两小节旋律')
  await button(page, '选择调号').first().click()
  await button(page, 'G 大调').click()
  await notes(page, 'number').last().click()
  await page.keyboard.type('n[17')
  await expect(status(page)).toContainText('F♯5')
  await notes(page, 'staff').last().click()
  await page.keyboard.press('1')
  await expect(status(page)).toContainText('G4')
  await page.keyboard.press('7')
  await expect(status(page)).toContainText('F♯5')
  await page.keyboard.press('[')
  await expect(button(page, '八分音符')).toHaveAttribute('aria-pressed', 'true')
  await expect(notes(page, 'number')).toHaveCount(10)
  await page.keyboard.press(']')
  await expect(notes(page, 'number')).toHaveCount(9)
  await expect(button(page, '四分音符')).toHaveAttribute('aria-pressed', 'true')
})

test('谱头直接换调和换拍，简五同步且不插入音符', async ({ page }) => {
  await loadSyntaxSample(page, '两小节旋律')
  const count = await notes(page, 'staff').count()
  const key = button(page,'选择调号').last()
  const meters = button(page,'选择拍号')
  await key.click()
  await page.keyboard.press('Escape')
  await expect(button(page,'连续录入')).toBeVisible()
  await key.click()
  await button(page,'D 大调').click()
  await expect(meters).toHaveCount(2)
  await meters.last().click()
  await button(page,'3/4').click()
  await meters.first().click()
  await expect(button(page,'3/4')).toHaveAttribute('aria-pressed','true')
  await page.keyboard.press('Escape')
  await expect(notes(page, 'staff')).toHaveCount(count)
  await page.keyboard.press('Control+z')
  await meters.first().click()
  await expect(button(page,'4/4')).toHaveAttribute('aria-pressed','true')
  await page.keyboard.press('Escape')
  await switchMode(page, '简谱')
  await key.click()
  await expect(button(page,'D 大调')).toHaveAttribute('aria-pressed','true')
  await button(page,'拍号').click()
  await button(page,'2/4').click()
  await meters.first().click()
  await expect(button(page,'2/4')).toHaveAttribute('aria-pressed','true')
})

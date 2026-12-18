import { expect, test, type Page } from '@playwright/test'

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
const source = (page: Page) => page.getByLabel('谱码内容')
const staff = (page: Page) => page.locator('.screen rect[data-layer=staff]')

async function open(page: Page, text: string) {
  await page.goto('/playground/#editor')
  await page.getByRole('button', { name: '切换到软键盘' }).click()
  await expect(button(page, '分享与导出')).toBeEnabled()
  await button(page, '谱码').click()
  await source(page).fill(text)
  await button(page, '应用谱码').click()
  await staff(page).first().click()
}

test('和弦输入可加低音与变音，相同按键可移除，退出后恢复单音编辑', async ({ page }) => {
  await open(page, 'G4/2 D5')
  const click = (name: string) => button(page, name).click()
  await click('和弦输入')
  await click('降八度')
  await click('C3')
  await click('升号')
  await page.keyboard.press('f')
  await expect(source(page)).toHaveValue('<G4 C3 F#3>/2 D5')
  await expect(button(page, '♯F3')).toHaveAttribute('aria-pressed', 'true')
  await click('♯F3')
  await expect(source(page)).toHaveValue('<G4 C3>/2 D5')
  await click('撤销')
  await expect(source(page)).toHaveValue('<G4 C3 F#3>/2 D5')
  await click('和弦输入')
  await staff(page).last().click()
  await click('♯A3')
  await expect(source(page)).toHaveValue('<G4 C3 F#3>/2 A#3')
})

test('同一和弦内按音选择符头，切换视图保留拼写、时值和各自的符头', async ({ page }) => {
  await open(page, '[nota view=mixed] <G4 C4 E4>/2')
  const click = (name: string) => button(page, name).click()
  await click('符号')
  await click('音符')
  await click('选择和弦音 E4')
  await click('叉形符头')
  await click('选择和弦音 C4')
  await click('菱形符头')
  const body = '!head(diamond,note=2) !head(x,note=3) <G4 C4 E4>/2'
  await expect(source(page)).toHaveValue('[nota view=mixed] ' + body)
  await click('选择和弦音 E4')
  await expect(button(page, '叉形符头')).toHaveAttribute('aria-pressed', 'true')
  await click('普通符头')
  await expect(source(page)).toHaveValue('[nota view=mixed] !head(diamond,note=2) <G4 C4 E4>/2')
  await click('返回录入')
  await click('撤销')
  await click('谱面设置')
  await click('简谱')
  await expect(source(page)).toHaveValue('[nota view=jianpu] ' + body)
  await click('五线谱')
  await expect(source(page)).toHaveValue('[nota] ' + body)
  await expect(page.locator('.print svg')).toContainText('\uE0A8')
  await expect(page.locator('.print svg')).toContainText('\uE0D9')
})

test('拖动和弦中间音，回到原位或取消不改谱，松手只更新该音', async ({ page }) => {
  const original = '[nota key=G] <C4 E4 G4> D4'
  await open(page, original)
  const note = (await staff(page).first().boundingBox())!
  const x = note.x + note.width / 2
  const lines = page.locator('.screen line[stroke-width="1"]')
  const e = (await lines.nth(4).boundingBox())!.y
  const f = (e + (await lines.nth(3).boundingBox())!.y) / 2
  const preview = page.locator('.screen .pitch-preview')
  async function drag() {
    await page.mouse.move(x, e)
    await page.mouse.down()
    await page.mouse.move(x, f)
    await expect(preview).toBeVisible()
    await expect(source(page)).toHaveValue(original)
  }
  await drag()
  await page.mouse.move(x, e)
  await expect(preview).toBeHidden()
  await page.mouse.up()
  await expect(source(page)).toHaveValue(original)

  const id = page.evaluate(() => new Promise<number>(resolve => {
    window.addEventListener('pointerdown', e => resolve(e.pointerId), { once: true })
  }))
  await drag()
  await page.locator('.nk-canvas .screen').dispatchEvent('pointercancel', { pointerId: await id })
  await expect(preview).toBeHidden()
  await page.mouse.up()
  await expect(source(page)).toHaveValue(original)

  await drag()
  await page.mouse.up()
  await expect(source(page)).toHaveValue('[nota key=G] <C4 F#4 G4> D4')
  await button(page, '撤销').click()
  await expect(source(page)).toHaveValue(original)
})

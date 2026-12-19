import { expect, test, type Page } from '@playwright/test'

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).first()
const source = (page: Page) => page.getByLabel('谱码内容')
async function apply(page: Page, text: string) {
  await page.goto('/playground/#editor')
  await page.getByRole('button', { name: '切换到软键盘' }).click()
  await expect(button(page, '分享与导出')).toBeEnabled()
  await button(page, '谱码').click()
  await source(page).fill(text)
  await button(page, '应用谱码').click()
  await expect(page.getByRole('alert')).toHaveCount(0)
}

test('简谱长休止的每个零都能选中同一休止', async ({ page }) => {
  const errors: Error[] = []
  page.on('pageerror', error => errors.push(error))
  await apply(page, '[nota view=jianpu,time=4/4] R/1 | G4/1')
  const notes = page.locator('.screen rect[data-layer=number]')
  for (const index of [1, 3]) {
    await notes.last().click()
    await notes.nth(index).click()
    await expect(page.locator('.screen rect[data-note].selected')).toHaveCount(4)
    await expect(button(page, '全音符')).toHaveAttribute('aria-pressed', 'true')
  }
  expect(errors).toEqual([])
})

test('对照谱上声部点选和弦中音仅修改该音', async ({ page }) => {
  await apply(page, '[nota view=mixed] <G4 C4 E4> D4')
  const digits = page.locator('.screen rect[data-layer=number]')
  await expect(digits).toHaveCount(4)
  await digits.nth(1).click()
  await page.keyboard.press('ArrowUp')
  await expect(source(page)).toHaveValue('[nota view=mixed] <G4 C4 E5> D4')
})

test('长音中间的谱号可修改且保持独立拍位', async ({ page }) => {
  await apply(page, '[nota time=4/4] !at(1/2){!toClef(bass)} C4/1')
  await button(page, '更改曲中谱号').click()
  await button(page, '中音谱号').click()
  await expect(source(page)).toHaveValue(/!at\(1\/2\)\{!toClef\(alto\)\} C4\/1/)
})

test('开启铅笔后在单独一行的空小节落音', async ({ page }) => {
  await apply(page, '[nota time=4/4] C4/1 | !lineBreak !empty | !lineBreak D4/1')
  await button(page, '连续录入').click()
  await page.locator('.screen rect[data-measure]').click()
  await expect(source(page)).toHaveValue(/C4\/1 \| !lineBreak [A-G]\d \| !lineBreak D4\/1/)
})

test('同音重叠时反复点击轮选声部，改音只作用于当前声部', async ({ page }) => {
  await apply(page, '[nota time=4/4] !voice(a){G4/2 A4/2} !voice(b){G4/2 E4/2}')
  const heads = page.locator('.screen rect[data-layer=staff]')
  const [x, y] = await heads.evaluateAll(nodes => {
    const [a, b] = nodes.map(n => n.getBoundingClientRect())
    return [(Math.max(a.left, b.left) + Math.min(a.right, b.right)) / 2,
            (Math.max(a.top, b.top) + Math.min(a.bottom, b.bottom)) / 2]
  })
  const current = page.getByLabel('选中音符')
  await page.mouse.click(x, y)
  await expect(current).toHaveText(/^[ab] ·/)
  const first = await current.textContent()
  await page.mouse.click(x, y)
  await expect(current).toHaveText(first!.startsWith('a') ? /^b ·/ : /^a ·/)
  await page.mouse.click(x, y)
  await expect(current).toHaveText(first!)
  await page.keyboard.press('ArrowUp')
  await expect(source(page)).toHaveValue(first!.startsWith('a')
    ? /!voice\(a\)\{G#4\/2 A4\/2\} !voice\(b\)\{G4\/2 E4\/2\}/
    : /!voice\(a\)\{G4\/2 A4\/2\} !voice\(b\)\{G#4\/2 E4\/2\}/)
})

test('右键锁定所属声部，解除锁定后可再次选到其他声部', async ({ page }) => {
  await apply(page, '[nota time=4/4] !voice(a){G4/1} !voice(b){C4/1}')
  const notes = page.locator('.screen rect[data-layer=staff]')
  await notes.last().click({ button: 'right' })
  await button(page, '锁定此声部').click()
  await expect(notes).toHaveCount(1)
  await expect(page.getByRole('status', { name: '选中音符' })).toContainText('b ·')
  await button(page, '解除锁定 · b').click()
  await expect(notes).toHaveCount(2)
  await notes.first().click()
  await expect(page.getByRole('status', { name: '选中音符' })).toContainText('a ·')
})

test('点击和弦中音指法后修改与撤销都保留原音顺序', async ({ page }) => {
  const original = '[nota view=mixed] !finger(5) !finger(1,note=2) !finger(3,note=3) <G4 C4 E4>'
  await apply(page, original)
  await button(page, '编辑 E4 指法 3').click()
  await button(page, '指法 4').click()
  await expect(source(page)).toHaveValue(original.replace('3,note=3', '4,note=3'))
  await button(page, '返回录入').click()
  await button(page, '撤销').click()
  await expect(source(page)).toHaveValue(original)
})

test('连续录入在谱外预览加线，填满后仅在下一小节落音时写入新小节', async ({ page }) => {
  await apply(page, '[nota time=4/4] !empty')
  await button(page, '连续录入').click()
  const svg = page.locator('.screen svg').first()
  const { x, top, step } = await svg.evaluate(s => {
    const [first, second] = Array.from(s.querySelectorAll('line'), l => l.getBoundingClientRect())
      .filter(box => box.width > s.getBoundingClientRect().width / 2)
    return { x: first.x + first.width * 0.65, top: first.y, step: (second.y - first.y) / 2 }
  })
  for (const [line, count] of [[-8, 4], [-1, 0], [10, 1], [11, 1], [18, 5]]) {
    await page.mouse.move(x, top + step * line)
    await expect(svg.locator('.note-preview')).toBeVisible()
    await expect(svg.locator('.note-preview line')).toHaveCount(count)
  }
  await page.mouse.click(x, top + step * 18)
  await expect(source(page)).toHaveValue(/B2$/)
  await page.keyboard.press('a')
  await page.keyboard.press('a')
  const next = svg.getByRole('button', { name: '下一小节' })
  await expect(next).toHaveCount(0)
  await page.keyboard.press('a')
  await expect(next).toBeVisible()
  const full = await source(page).inputValue()
  expect(full).toMatch(/B2 A4 A4 A4$/)
  await page.keyboard.press('Escape')
  await expect(next).toHaveCount(0)
  await expect(source(page)).toHaveValue(full)
  await button(page, '连续录入').click()
  await next.click()
  await expect(source(page)).toHaveValue(/B2 A4 A4 A4 \| [A-G]4$/)
  await button(page, '撤销').click()
  await expect(source(page)).toHaveValue(full)
})

test('铅笔点击休止符及其下方时原位录入，后续小节不移位', async ({ page }) => {
  const original = '[nota time=4/4] Fb5/2 R R | D5/8 B4/8 G4/8 D4/8 R/2'
  await apply(page, original)
  await button(page, '连续录入').click()
  const notes = page.locator('.screen rect[data-layer=staff]')
  await notes.nth(1).click()
  await expect(source(page)).toHaveValue(original.replace('R R', 'B4 R'))
  await expect(button(page, '连续录入')).toHaveAttribute('aria-pressed', 'true')
  const rest = await notes.nth(2).boundingBox()
  await page.mouse.click(rest!.x + rest!.width / 2 + 2, rest!.y + rest!.height + 5)
  await expect(source(page)).toHaveValue(/Fb5\/2 B4 [A-G]4 \| D5\/8 B4\/8 G4\/8 D4\/8 R\/2$/)
  await expect(page.locator('.screen .beat-issue')).toHaveCount(0)
  await button(page, '撤销').click()
  await expect(source(page)).toHaveValue(original.replace('R R', 'B4 R'))
})

test('组合删除连同时值移除休止符，撤销恢复原谱', async ({ page }) => {
  const original = '[nota time=4/4] C4/2 R D4 R | G4/1'
  await apply(page, original)
  await page.locator('.screen rect[data-layer=staff]').nth(1).click()
  await page.keyboard.press('Meta+Backspace')
  await expect(source(page)).toHaveValue('[nota time=4/4] C4/2 D4 R | G4/1')
  await page.keyboard.press('Meta+z')
  await expect(source(page)).toHaveValue(original)
})

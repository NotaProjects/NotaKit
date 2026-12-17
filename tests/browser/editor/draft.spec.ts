import '../../setup'
import { Session } from '../../../.generated/nota_wasm'
import { expect, test, type Page } from '@playwright/test'

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).first()
const source = (page: Page) => page.getByLabel('谱码内容')
async function load(page: Page, value: string) {
  await source(page).fill(value)
  await button(page, '应用谱码').click()
  await expect(page.getByRole('alert')).toHaveCount(0)
}
test.beforeEach(async ({ page }) => {
  await page.goto('/playground/#editor')
  await page.getByRole('button', { name: '切换到软键盘' }).click()
  await button(page, '谱码').click()
})

test('空声部可补音，选中空小节不会误写到相邻小节', async ({ page }) => {
  await load(page, '[nota time=2/4] !voice(a){C4 D4 | F4 G4} !voice(b){!empty | !empty}')
  await button(page, '符号').click()
  await button(page, '谱表与声部').click()
  await button(page, '编辑声部 b').click()
  const blanks = page.locator('.screen rect[data-measure]')
  await expect(blanks).toHaveCount(2)
  await blanks.first().click()
  await page.keyboard.press('e')
  await expect(source(page)).toHaveValue(/!voice\(b\)\{E4 \| !empty\}/)
  await blanks.first().click()
  await button(page, 'F4').click()
  await expect(source(page)).toHaveValue(/!voice\(b\)\{E4 \| F4\}/)
  await button(page, '撤销').click()
  await expect(blanks).toHaveCount(1)
})

test('草稿与文本重开后改长音符均消耗相邻休止，回传换行保留历史', async ({ page }) => {
  await load(page, '[nota time=2/4] C4 D4 | E4 F4')
  const notes = page.locator('.screen rect[data-note]')
  await notes.first().click()
  await button(page, '八分音符').click()
  const code = await source(page).inputValue()
  await load(page, code.replace('| ', '|\n'))
  await expect(button(page, '撤销')).toBeEnabled()
  await expect(page.locator('rect.selected')).toHaveCount(1)
  const session = new Session(code, true)
  const buffer = Buffer.from(session.draft())
  session.free()
  await button(page, '新建').click()
  await button(page, '打开乐谱').click()
  const dialog = page.getByRole('dialog', { name: '打开乐谱' })
  await dialog.locator('input[type=file]').setInputFiles({ name: 'draft.json', mimeType: 'application/json', buffer })
  await expect(dialog).toBeHidden()
  await notes.first().click()
  await button(page, '四分音符').click()
  await expect(source(page)).toHaveValue('[nota time=2/4] C4 D4 | E4 F4')
  await load(page, code)
  await notes.first().click()
  await button(page, '四分音符').click()
  await expect(source(page)).toHaveValue('[nota time=2/4] C4 D4 | E4 F4')
})

test('编号的作答谱分为两行，纸面无交互覆盖层', async ({ page }) => {
  await page.getByLabel('加载示例').selectOption({ label: '旋律补写' })
  const paper = page.locator('.print svg')
  await expect(paper).toContainText('①')
  await expect(paper).toContainText('④')
  await expect(paper.locator('.beat-issue,[data-measure],[data-note]')).toHaveCount(0)
  const markers = await paper
    .locator('text')
    .evaluateAll((nodes) => nodes.filter((n) => /^[①②③④]$/.test(n.textContent!)).map((n) => n.textContent))
  expect(markers).toEqual(['①', '②', '③', '④'])
  await page.emulateMedia({ media: 'print' })
  const y = await paper
    .locator('text')
    .evaluateAll((nodes) =>
      nodes.filter((n) => /^[①②③④]$/.test(n.textContent!)).map((n) => n.getBoundingClientRect().y)
    )
  expect(y[2]).toBeGreaterThan(y[1] + 20)
  expect(y[3]).toBeCloseTo(y[2])
})

test('空小节的固定文字可直接编辑，插入的小节可以接着落音', async ({ page }) => {
  await load(page, '[nota time=2/4] C4 D4 | !at(1/4){!text("慢")} !empty | E4 F4')
  await button(page, '编辑上方文字').click()
  await page.getByLabel('记号内容').fill('渐慢')
  await button(page, '确定').click()
  await expect(source(page)).toHaveValue(/!at\(1\/4\)\{!text\("渐慢"\)\} !empty/)
  await button(page, '第 1 小节线').click()
  await button(page, '后插小节').click()
  await button(page, 'G4').click()
  await expect(source(page)).toHaveValue(/C4 D4 \| G4 \| !at/)
  await button(page, '撤销').click()
  await expect(source(page)).toHaveValue(/C4 D4 \| !empty \| !at/)
})

import { expect, test, type Page } from '@playwright/test'

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).first()
async function open(page: Page, source: string) {
  await page.goto('/playground/#editor')
  await button(page, '切换到软键盘').click()
  await button(page, '谱码').click()
  const code = page.getByLabel('谱码内容')
  await code.fill(source)
  await button(page, '应用谱码').click()
  return code
}

test('多小节重复可展开或整组移除，撤销恢复引用', async ({ page }) => {
  const source = '[nota time=4/4] C4/1 | D4/1 | !repeatBars(2)'
  const code = await open(page, source)
  for (const [action, result] of [['展开为音符', 'C4/1 | D4/1'], ['移除整组重复并保留空小节', '!empty | !empty']]) {
    await page.locator('.screen rect[data-note]').last().click()
    await button(page, '符号').click()
    await button(page, action).click()
    await expect(code).toHaveValue('[nota time=4/4] C4/1 | D4/1 | ' + result)
    await button(page, '返回录入').click()
    await button(page, '撤销').click()
    await expect(code).toHaveValue(source)
  }
})

test('插节可先展开受影响的重复，撤销同时还原节界和重复', async ({ page }) => {
  const source = '[nota time=4/4] C4/1 | !repeatBar'
  const code = await open(page, source)
  await button(page, '第 1 小节线').click()
  await button(page, '后插小节').click()
  await expect(code).toHaveValue(source)
  await button(page, '先展开受影响的重复').click()
  await expect(code).toHaveValue('[nota time=4/4] C4/1 | !empty | C4/1')
  await button(page, '撤销').click()
  await expect(code).toHaveValue(source)
})

test('新声部可在指定小节参与录入，删除后可撤销', async ({ page }) => {
  const code = await open(page, '[nota time=4/4] C4/1 | D4/1')
  const voices = async () => {
    await button(page, '符号').click()
    await button(page, '谱表与声部').click()
  }
  await voices()
  await button(page, '新增声部').click()
  await expect(page.getByLabel('新声部名')).toHaveValue('声部2')
  await page.getByLabel('新声部名').fill('低声部')
  await button(page, '创建').click()
  await expect(code).toHaveValue(/!voice\(低声部\)/)
  await button(page, '小节参与').click()
  await page.getByLabel('目标小节').selectOption({ label: '第 2 小节' })
  await button(page, '参与本小节').click()
  await button(page, '返回录入').click()
  await button(page, 'G4').click()
  await expect(code).toHaveValue(/低声部\)\{!absent \| G4/)
  const withVoice = await code.inputValue()
  await voices()
  await button(page, '删除声部').click()
  await button(page, '删除').click()
  await button(page, '确认移除').click()
  await expect(code).not.toHaveValue(/低声部/)
  await button(page, '返回录入').click()
  await button(page, '撤销').click()
  await expect(code).toHaveValue(withVoice)
})

test('空小节固定文字在录入后保留拍位', async ({ page }) => {
  const code = await open(page, '[nota time=4/4] !empty')
  await button(page, '符号').click()
  await button(page, '留空与标注').click()
  await button(page, '固定拍位记号').click()
  await page.getByLabel('拍位', { exact: true }).selectOption({ label: '第 2 拍' })
  await page.getByLabel('固定记号内容').fill('慢')
  await button(page, '添加固定记号').click()
  await expect(code).toHaveValue(/!at\(1\/4\)\{!text\("慢"\)\} !empty/)
  await button(page, '返回录入').click()
  await button(page, 'C4').click()
  await expect(code).toHaveValue(/!at\(1\/4\)\{!text\("慢"\)\} C4/)
})

test('跨谱表从已有谱表中选择，单谱表时不可用', async ({ page }) => {
  const code = await open(page, '[nota time=4/4] C4/1')
  await button(page, '符号').click()
  await button(page, '谱表与声部').click()
  await expect(button(page, '跨谱表')).toBeDisabled()
  await button(page, '谱表').click()
  await button(page, '新增谱表').click()
  await button(page, '创建').click()
  await expect(code).toHaveValue(/!staff\(谱表2,bass\)/)
  await button(page, '返回录入').click()
  await code.fill('[nota time=4/4] !group(brace){!staff(高,treble){C5/1} !staff(低,bass){G3/1}}')
  await button(page, '应用谱码').click()
  await page.locator('.screen rect[data-note]').first().click()
  await button(page, '符号').click()
  await button(page, '谱表与声部').click()
  await button(page, '跨谱表').click()
  await expect(page.getByRole('combobox', { name: '目标谱表' })).toContainText('低 · 低音谱号')
  await button(page, '应用').click()
  await expect(code).toHaveValue(/!onStaff\(低\)/)
})

test('手机可用音名键插入倚音，默认沿用主音八度', async ({ page }) => {
  const code = await open(page, '[nota time=4/4] C5/1')
  await page.setViewportSize({ width: 390, height: 844 })
  await page.locator('.screen rect[data-note]').first().click()
  await button(page, '符号').click()
  await button(page, '奏法与装饰').click()
  await button(page, '插入倚音…').click()
  await button(page, 'D').click()
  await button(page, '升').click()
  await button(page, '插入 D♯5').click()
  await expect(code).toHaveValue(/!grace\{D#5\/8\} C5\/1/)
})

test('选用已有的具名 Segno，按小节跳转', async ({ page }) => {
  const code = await open(page, '[nota time=4/4] !segno(A) C4/1 | !segno(B) D4/1 | E4/1')
  await page.locator('.screen rect[data-note]').last().click()
  await button(page, '符号').click()
  await button(page, '反复与跳转').click()
  await button(page, 'D.S.').click()
  await page.getByRole('combobox', { name: 'Segno' }).selectOption('B')
  await button(page, '应用记号').click()
  await expect(code).toHaveValue(/!ds\(B\)/)
})

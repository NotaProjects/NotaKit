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

test('编辑印刷编号和分部名称，保留节序和其他分部', async ({ page }) => {
  const code = await open(page, '!part("弦乐"){C4 | D4} !part("钢琴"){E4 | F4}')
  await button(page, '第 1 小节线').click()
  await page.getByLabel('印刷小节号').fill('A1')
  await page.getByLabel('印刷小节号').press('Enter')
  await expect(code).toHaveValue(/!barNumber\("A1"\)/)
  await button(page, '选中本小节').click()
  await button(page, '符号').click()
  await button(page, '谱表与声部').click()
  await button(page, '分部').click()
  await button(page, '重命名').click()
  await page.getByLabel('目标分部').selectOption({ label: '弦乐' })
  await page.getByLabel('分部名称').fill('小提琴 I')
  await button(page, '应用').click()
  await expect(code).toHaveValue(/!part\("小提琴 I"\).*"A1".*!part\("钢琴"\)/)
  await button(page, '返回录入').click()
  await button(page, '撤销').click()
  await expect(code).toHaveValue(/!part\("弦乐"\).*"A1"/)
})

test('选中连音组后修改括号，逐音填词时选词内位置', async ({ page }) => {
  const code = await open(page, '!triplet{!lyric("Hel") C4/8 D4/8 E4/8}')
  await page.locator('.screen rect[data-note]').first().click()
  await button(page, '符号').click()
  await button(page, '连音组').click()
  await page.getByLabel('连音括号').selectOption({ label: '只显示数字' })
  await button(page, '应用').click()
  await expect(code).toHaveValue(/!triplet\(bracket=false\)/)
  await button(page, '符号').click()
  await button(page, '歌词').click()
  await page.getByLabel('歌词词内位置').selectOption({ label: '词首' })
  await expect(code).toHaveValue(/!lyric\("Hel",position=begin\)/)
})

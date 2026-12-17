import { expect, test, type Page } from '@playwright/test'

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
const recover = (page: Page) => page.getByRole('button', { name: /^恢复 / })

async function create(page: Page, title: string) {
  await page.goto('/studio/')
  await page.getByRole('button', { name: /^新建乐谱/ }).click()
  await page.getByRole('dialog').getByLabel('标题').fill(title)
  await button(page, '创建').click()
  await page.keyboard.press('c')
  await expect(page.locator('rect[data-layer=staff]')).toHaveCount(1)
}
async function settings(page: Page) {
  await button(page, '文件').click()
  await page.getByRole('menuitem', { name: '工作台设置' }).click()
  return page.getByRole('checkbox', { name: '自动恢复' })
}
async function save(page: Page) {
  await page.evaluate(() => {
    Object.assign(window, {
      showSaveFilePicker: async () => (await navigator.storage.getDirectory()).getFileHandle('副本.notascore', { create: true }),
    })
  })
  await page.keyboard.press('Control+s')
  await button(page, '选择位置…').click()
  await expect(page.getByRole('img', { name: '未保存' })).toBeHidden()
}

test('只有最后修改的乐谱可恢复，其他窗口保存和关闭不清除它', async ({ page, context }) => {
  const second = await context.newPage()
  const home = await context.newPage()
  await home.goto('/studio/')
  await create(page, '甲')
  await expect(recover(home)).toHaveAccessibleName('恢复 甲')
  await create(second, '乙')
  await expect(recover(home)).toHaveAccessibleName('恢复 乙')
  await page.bringToFront()
  await save(page)
  await button(page, '返回欢迎页').click()
  await expect(recover(page)).toHaveAccessibleName('恢复 乙')
  await second.close()
  await recover(page).click()
  await expect(page).toHaveTitle('乙 · Nota Studio')
  await expect(page.locator('rect[data-layer=staff]')).toHaveCount(1)
  page.once('dialog', dialog => dialog.accept())
  await button(page, '返回欢迎页').click()
  await expect(recover(home)).toHaveCount(0)
  await home.reload()
  await expect(home.getByRole('main', { name: '欢迎页' })).toBeVisible()
  await expect(recover(home)).toHaveCount(0)
})

test('撤销到保存点或写回文件后清除对应的恢复记录', async ({ page, context }) => {
  const home = await context.newPage()
  await home.goto('/studio/')
  await page.goto('/studio/')
  await button(page, '打开示例 溪边小曲').click()
  await button(page, '升高半音').click()
  await expect(recover(home)).toHaveAccessibleName('恢复 溪边小曲')
  await button(page, '撤销').click()
  await expect(recover(home)).toHaveCount(0)
  await button(page, '重做').click()
  await expect(recover(home)).toHaveAccessibleName('恢复 溪边小曲')
  await save(page)
  await expect(recover(home)).toHaveCount(0)
})

test('关闭自动恢复会清除本机副本，已打开的其他窗口不再写入', async ({ page, context }) => {
  await page.goto('/studio/')
  const other = await context.newPage()
  await create(other, '练习')
  await expect(recover(page)).toHaveAccessibleName('恢复 练习')
  const toggle = await settings(page)
  await expect(toggle).toBeChecked()
  page.once('dialog', dialog => dialog.accept())
  await toggle.click()
  await expect(toggle).not.toBeChecked()
  await expect(recover(page)).toHaveCount(0)
  await other.keyboard.press('d')
  await expect(other.locator('rect[data-layer=staff]')).toHaveCount(2)
  other.once('dialog', dialog => dialog.accept())
  await other.reload()
  await expect(await settings(other)).not.toBeChecked()
  await other.keyboard.press('Escape')
  await expect(recover(other)).toHaveCount(0)
})

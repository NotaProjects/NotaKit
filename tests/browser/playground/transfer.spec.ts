import { readFile } from 'node:fs/promises'
import { expect, test, type Page } from '@playwright/test'

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
const field = (page: Page) => page.getByLabel('谱码内容')
async function apply(page: Page, text: string) {
  await field(page).fill(text)
  await button(page, '应用谱码').click()
  await expect(field(page)).toHaveValue(text)
}

test.beforeEach(async ({ page }) => {
  await page.goto('/playground/#editor')
  await button(page, '谱码').click()
})

test('分享的 .nota 和复制的谱码一致，拖回开始页后替换当前内容', async ({ page }) => {
  await apply(page, 'C4 D4 E4 F4')
  await page.evaluate(() => {
    Object.defineProperty(navigator, 'clipboard', { value: {
      writeText: async (text: string) => sessionStorage.setItem('copied', text),
    } })
  })
  await button(page, '分享与导出').click()
  await page.getByRole('button', { name: /复制 NotaScript/ }).click()
  const copied = await page.evaluate(() => sessionStorage.getItem('copied'))
  expect(copied).toBe('C4 D4 E4 F4')
  await button(page, '分享与导出').click()
  const download = page.waitForEvent('download')
  await page.getByRole('button', { name: /下载乐谱文件/ }).click()
  const item = await download
  expect(item.suggestedFilename()).toMatch(/\.nota$/)
  const data = await readFile(await item.path(), 'utf8')
  expect(data).toBe(copied)
  await apply(page, 'G4 A4')
  await button(page, '开始').click()
  const dataTransfer = await page.evaluateHandle(script => {
    const files = new DataTransfer()
    files.items.add(new File([script], '旋律.nota'))
    return files
  }, data)
  await page.locator('main').dispatchEvent('dragover', { dataTransfer })
  await expect(page.getByText(/松开以打开/)).toBeVisible()
  await page.locator('main').dispatchEvent('drop', { dataTransfer })
  await expect(page).toHaveURL(/#editor$/)
  await expect(field(page)).toHaveValue(data)
})

test('打开乐谱可纠正错误谱码，切换页面保留修改，刷新回到示例', async ({ page }) => {
  const original = await field(page).inputValue()
  await apply(page, 'D4')
  await button(page, '打开乐谱').click()
  const paste = page.getByLabel('或粘贴 NotaScript')
  await paste.fill('!unknown(')
  await button(page, '打开谱码').click()
  await expect(page.getByRole('alert')).toBeVisible()
  await paste.fill('F4 A4')
  await button(page, '打开谱码').click()
  await expect(field(page)).toHaveValue(/F4 A4/)
  await button(page, '开始').click()
  await page.getByRole('link', { name: '继续编辑' }).click()
  await expect(field(page)).toHaveValue(/F4 A4/)
  await page.reload()
  await button(page, '谱码').click()
  await expect(field(page)).toHaveValue(original)
})

test('临时隐藏谱头不改谱码，导入分享文件后可恢复标题和署名', async ({ page }) => {
  await page.getByLabel('谱码示例').selectOption({ label: '标题与署名' })
  const screen = page.locator('.nk-canvas .screen')
  await expect(screen).toContainText('春日小调')
  await button(page, '接入代码').click()
  await page.getByLabel('临时隐藏谱头').check()
  await expect(page.locator('pre code')).toContainText(':layout-options="{ showHeader: false }"')
  await expect(screen).not.toContainText('春日小调')
  await button(page, '分享与导出').click()
  await expect(page.getByText(/仍包含标题或署名/)).toBeVisible()
  const download = page.waitForEvent('download')
  await page.getByRole('button', { name: /下载乐谱文件/ }).click()
  const file = await download
  await page.goto('/playground/')
  await page.reload()
  await page.getByRole('button', { name: /打开乐谱/ }).click()
  await page.getByRole('dialog').locator('input[type=file]').setInputFiles({
    name: file.suggestedFilename(), mimeType: 'text/plain', buffer: await readFile(await file.path()),
  })
  await expect(screen).toContainText('春日小调')
  await expect(screen).toContainText('小舟')
})

test('把当前谱码作为新作品打开时，撤销不会回到原作', async ({ page }) => {
  await page.locator('.nk-canvas rect[data-layer=staff]').first().click()
  await page.keyboard.press('e')
  await expect(button(page, '撤销')).toBeEnabled()
  const text = await field(page).inputValue()
  await button(page, '打开乐谱').click()
  await page.getByLabel('或粘贴 NotaScript').fill(text)
  await button(page, '打开谱码').click()
  await expect(page.getByRole('dialog')).toBeHidden()
  await expect(button(page, '撤销')).toBeDisabled()
  await expect(field(page)).toHaveValue(text)
})

import { expect, type Page } from '@playwright/test'
import { readFile } from 'node:fs/promises'

export async function reopenScore(page: Page, reload = true) {
  const click = (name: string) => page.getByRole('button', { name, exact: true }).click()
  await click('分享与导出')
  const pending = page.waitForEvent('download')
  await page.getByRole('button', { name: /下载乐谱文件/ }).click()
  const file = await pending
  const buffer = await readFile(await file.path())
  if (reload) await page.reload()
  else await click('新建')
  await click('打开乐谱')
  const dialog = page.getByRole('dialog', { name: '打开乐谱' })
  await dialog.locator('input[type=file]').setInputFiles({ name: file.suggestedFilename(), mimeType: 'text/plain', buffer })
  await expect(dialog).toBeHidden()
}

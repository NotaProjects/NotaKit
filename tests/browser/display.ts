import type { Page } from '@playwright/test'

export async function switchMode(page: Page, mode: string) {
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await button('谱面设置').click()
  await button(mode).click()
  await button('返回录入').click()
}

export async function loadSyntaxSample(page: Page, label: string) {
  await page.getByRole('button', { name: '谱码', exact: true }).click()
  await page.getByLabel('谱码示例').selectOption({ label })
  await page.getByRole('button', { name: '收起', exact: true }).click()
}

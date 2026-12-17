import { expect, test } from '@playwright/test'
import { parse, compileScript } from 'vue/compiler-sfc'

function checkExample(code: string) {
  const { descriptor, errors } = parse(code)
  expect(errors).toEqual([])
  compileScript(descriptor, { id: 'example', inlineTemplate: true })
}

test('从引导页进入配置，变更立即反映到组件和接入代码', async ({ page }) => {
  await page.goto('/playground/')
  await page.getByRole('link', { name: '配置 Vue 组件' }).click()
  const options = page.getByRole('group', { name: '接入选项' })
  await options.getByLabel('输入方式').selectOption('keyboard')
  await options.getByLabel('界面配色').fill('#7c3aed')
  await expect(page.locator('.nk-canvas')).toHaveCSS('--nk-accent', '#7c3aed')
  await options.getByLabel('面板显示方式').selectOption('inline')
  await options.getByLabel('当前谱式').selectOption('jianpu')
  await options.getByLabel('隐藏内置谱式切换').check()
  await options.getByLabel('快捷位 1').selectOption('lyrics')
  await expect(page.getByRole('group', { name: '软键盘' }).getByRole('button', { name: '歌词', exact: true })).toBeVisible()
  const code = page.locator('pre code')
  for (const text of ['theme="#7c3aed"', 'panel-mode="inline"', 'hide-modes', "['lyrics']", 'view=jianpu']) {
    await expect(code).toContainText(text)
  }
  checkExample(await code.innerText())
  await page.getByRole('button', { name: '开始', exact: true }).click()
  await page.reload()
  await page.getByRole('link', { name: '打开编辑器' }).click()
  await expect(page.getByRole('button', { name: '分享与导出' })).toBeEnabled()
})

test('插谱弹窗取消不修改原题，确定后只替换选中的谱例', async ({ page }) => {
  await page.goto('/playground/')
  await page.getByRole('link', { name: /题干和选项/ }).click()
  const stem = page.getByRole('button', { name: '编辑题干谱例' }).locator('svg')
  const option = page.getByRole('button', { name: '编辑选项 A谱例' })
  const drawing = option.locator('svg')
  const original = await drawing.innerHTML()
  const question = await stem.innerHTML()
  for (const action of ['取消', '确定']) {
    await option.click()
    const modal = page.getByRole('dialog')
    await modal.locator('rect[data-layer=staff]').first().click()
    await modal.getByRole('button', { name: 'C4', exact: true }).click()
    await modal.getByRole('button', { name: action, exact: true }).click()
    await expect(modal).toBeHidden()
    if (action === '取消') expect(await drawing.innerHTML()).toBe(original)
    else await expect.poll(() => drawing.innerHTML()).not.toBe(original)
    expect(await stem.innerHTML()).toBe(question)
  }
  await page.getByRole('button', { name: '接入代码' }).click()
  const example = await page.locator('pre code').innerText()
  expect(example).toContain('C4/8 A4/8')
  checkExample(example)
})

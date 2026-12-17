import { reopenScore } from '../reopenScore'
import { loadSyntaxSample } from '../display'
import { readFile } from 'node:fs/promises'
import { expect, test } from '@playwright/test'

test('窄栏带歌词的对照谱可以独立打开，打印时隐藏光标和选中状态', async ({ page }) => {
  await page.goto('/playground/#editor')
  await page.getByRole('button', { name: '切换到软键盘' }).click()
  await loadSyntaxSample(page, '和弦与双段歌词')
  await page.getByRole('button', {name:'谱面设置'}).click()
  await page.getByRole('button', {name:'窄栏'}).click()
  await page.getByRole('button', {name:'返回录入'}).click()
  await page.locator('.screen rect[data-layer=staff]').first().click()
  await page.keyboard.press('n')
  await page.context().setOffline(true)
  const downloaded = page.waitForEvent('download')
  await page.getByRole('button', { name: '分享与导出' }).click()
  await page.getByRole('button', { name: /导出 SVG/ }).click()
  const svg = await readFile(await (await downloaded).path(), 'utf8')
  expect(svg).not.toMatch(/selected|caret|data-note/)
  expect(svg).toContain('晶')
  expect(svg).toContain('星')
  // 导出物可独立分发，随附用到的字体和许可。
  expect(svg).toContain('Tinos Project Authors')
  expect(svg).toContain('Steinberg Media Technologies')
  const preview = await page.context().newPage()
  await preview.route('**/score.svg', route => route.fulfill({ contentType: 'image/svg+xml', body: svg }))
  await preview.goto('http://127.0.0.1/score.svg')
  const faces = await preview.evaluate(async () => {
    const loaded = await Promise.all(Array.from(document.fonts, font => font.load()))
    return loaded.map(font => font.family)
  })
  expect(faces).toEqual(expect.arrayContaining(['Bravura', 'NotaTinos']))
  await preview.close()
  const size = await page.evaluate(async data => {
    const image = new Image()
    const url = URL.createObjectURL(new Blob([data], { type: 'image/svg+xml' }))
    try {
      image.src = url
      await image.decode()
      return [image.naturalWidth, image.naturalHeight]
    } finally {
      URL.revokeObjectURL(url)
    }
  }, svg)
  expect(size[0]).toBeLessThanOrEqual(300)
  expect(size[1]).toBeGreaterThan(0)
  await page.getByRole('application').focus()
  await page.keyboard.press('Escape')
  await page.emulateMedia({ media: 'print' })
  await expect(page.getByRole('application')).toHaveCSS('outline-style', 'none')
  await expect(page.getByRole('button', { name: '分享与导出' })).toBeHidden()
  await expect(page.locator('.screen')).toBeHidden()
  await expect(page.locator('.print svg')).toBeVisible()
  await page.pdf({ path: test.info().outputPath('窄栏对照谱.pdf'), displayHeaderFooter: false })
})

test('A4 自动分页保留三声部整组、手动换页和后页点选', async ({ page }) => {
  await page.goto('/playground/#editor')
  const click = (name: string) => page.getByRole('button', { name, exact: true }).click()
  await click('切换到软键盘')
  await click('谱码')
  const source = page.getByLabel('谱码内容')
  const parts = ['C5', 'G4', 'E4'].map((pitch, i) => {
    const bars = Array.from({ length: 13 }, (_, j) =>
      (j === 0 ? '' : j === 12 ? '!pageBreak ' : '!lineBreak ') +
      '!lyric("' + (i + 1) + '-' + (j + 1) + '") ' + pitch + '/1')
    return '!staff(s' + i + ',treble){' + bars.join(' | ') + '}'
  })
  await source.fill('[nota time=4/4] !group(bracket){' + parts.join(' ') + '}')
  await click('应用谱码')
  await click('谱面设置')
  await click('分页')
  await expect(source).toHaveValue(/paper=A4/)
  const sheets = page.locator('.print svg')
  await expect.poll(() => sheets.count()).toBeGreaterThan(2)
  const groups = await sheets.evaluateAll(nodes => nodes.map(svg => ({
    text: Array.from(svg.querySelectorAll('text'), t => t.textContent).filter(t => t?.includes('-')),
    ratio: (svg as SVGSVGElement).viewBox.baseVal.width / (svg as SVGSVGElement).viewBox.baseVal.height,
  })))
  for (const group of groups) {
    expect(group.ratio).toBeCloseTo(210 / 297, 5)
    expect(group.text.length).toBeGreaterThan(0)
    for (const label of group.text) {
      for (const voice of [1, 2, 3]) expect(group.text).toContain(voice + '-' + label!.split('-')[1])
    }
  }
  expect(groups.flatMap(g => g.text)).toHaveLength(39)
  expect(groups.at(-1)?.text).toHaveLength(3)
  await click('返回录入')
  const last = page.locator('.screen rect[data-note]').last()
  await last.click()
  await expect(last).toHaveClass(/selected/)
  await click('谱面设置')
  await click('连续')
  await expect(sheets).toHaveCount(2)
  await expect(source).not.toHaveValue(/paper=A4/)
})

test('页面设置按毫米定位，切换横向后可恢复默认、撤销并重新载入', async ({ page }) => {
  await page.goto('/playground/#editor')
  const click = (name: string) => page.getByRole('button', { name, exact: true }).click()
  await click('谱码')
  const source = page.getByLabel('谱码内容')
  await source.fill('[nota view=jianpu] C4 D4 | !pageBreak G4')
  await click('应用谱码')
  await click('谱面设置')
  await click('分页')
  await page.getByLabel('纸张尺寸').selectOption('A5')
  await click('横向')
  const svg = page.locator('.screen svg[data-paper=A5]').first()
  const pages = page.locator('.print svg')
  await expect(pages).toHaveCount(2)
  const offset = () => svg.evaluate(el => {
    const box = el.getBoundingClientRect()
    const first = el.querySelector('g')!.getBoundingClientRect()
    return (first.left - box.left) / box.width * 210
  })
  const initial = await offset()
  const left = page.getByLabel('左页边距（毫米）')
  await left.fill('210')
  await left.press('Enter')
  await expect(page.getByRole('alert')).toContainText('页边距过大')
  await left.fill('25')
  await left.press('Enter')
  await expect(source).toHaveValue(/paper=A5,orientation=landscape,margins=\(15mm,15mm,15mm,25mm\)/)
  await expect.poll(offset).toBeCloseTo(initial + 10, 1)
  await click('恢复默认')
  await expect(source).toHaveValue(/paper=A4/)
  await click('返回录入')
  await click('撤销')
  await expect(svg).toBeVisible()
  await reopenScore(page)
  await expect(svg).toBeVisible()
  const size = await pages.first().evaluate(el => ['width', 'height'].map(s => parseFloat(el.getAttribute(s)!) * 25.4 / 72))
  expect(size[0]).toBeCloseTo(210)
  expect(size[1]).toBeCloseTo(148)
})

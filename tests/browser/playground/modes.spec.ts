import { reopenScore } from '../reopenScore'
import { switchMode } from '../display'
import { expect, test, type Page } from '@playwright/test'

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
const source = (page: Page) => page.getByLabel('谱码内容')

test.beforeEach(async ({ page }) => {
  await page.goto('/playground/#editor')
  await page.getByRole('button', { name: '切换到软键盘' }).click()
  await expect(button(page, '分享与导出')).toBeEnabled()
  await button(page, '谱码').click()
})

test('无谱线在光标处插入，独立撤销和重开，原来的旋律与选区不变', async ({ page }) => {
  const click = (name: string) => button(page, name).click()
  const original = await source(page).inputValue()
  await page.locator('.screen rect[data-layer=staff]').nth(1).click()
  await switchMode(page, '无谱线')
  await expect(button(page, 'C4')).toBeDisabled()
  await click('四分音符')
  await click('八分音符')
  await click('八分休止符')
  const first = '!symbol(quarterNote) !symbol(eighthNote) !symbol(eighthRest)'
  await expect(source(page)).toHaveValue(first)
  await page.keyboard.press('ArrowLeft')
  await click('符号')
  await click('力度')
  await click('mf')
  const inserted = first.replace('!symbol(eighthRest)', '!symbol(mf) !symbol(eighthRest)')
  await expect(source(page)).toHaveValue(inserted)
  await page.keyboard.press('Backspace')
  await expect(source(page)).toHaveValue(first)
  await switchMode(page, '简五对照')
  await expect(source(page)).toHaveValue(original)
  await expect(page.getByRole('status', { name: '选中音符' })).toContainText('第 2 音')
  await switchMode(page, '无谱线')
  await click('撤销')
  await expect(source(page)).toHaveValue(inserted)
  await click('退格')
  await expect(source(page)).toHaveValue(first)
  await click('撤销')
  await reopenScore(page)
  await button(page, '谱面设置').click()
  await expect(button(page,'无谱线')).toHaveAttribute('aria-pressed','true')
  await button(page, '返回录入').click()
  await click('谱码')
  await expect(source(page)).toHaveValue(inserted)
  await expect(page.locator('.print text')).toHaveCount(4)
  await expect(page.locator('.print .caret')).toHaveCount(0)
})

test('单线谱保留原本的音高，X 和休止符独立计时', async ({page}) => {
  const click = (name: string) => button(page, name).click()
  await source(page).fill('[nota time=2/4] <C4 E4 G4> D5')
  await click('应用谱码')
  await switchMode(page, '单线谱')
  await expect(source(page)).toHaveValue('[nota view=single,time=2/4] <C4 E4 G4> D5')
  await click('节奏音符')
  await click('四分休止符')
  await expect(page.locator('.screen .beat-issue')).toHaveCount(0)
  await expect(page.locator('.screen rect[data-note]')).toHaveCount(4)
  await switchMode(page, '五线谱')
  await expect(source(page)).toHaveValue('[nota time=2/4] <C4 E4 G4> D5 | X R')
})

test('歌词 Tab 同段跳过休止，跨段正反向移动，只有加号新增段落', async ({page}) => {
  await source(page).fill('!lyric("春","花") C4 R !lyric("天","开") D4')
  await button(page, '应用谱码').click()
  await button(page, '符号').click()
  await button(page, '歌词').click()
  const row = (n: number) => page.getByLabel('第' + n + '段', {exact:true})
  await row(1).press('Tab')
  await expect(row(1)).toBeFocused()
  await expect(row(1)).toHaveValue('天')
  await page.keyboard.press('Tab')
  await expect(row(2)).toBeFocused()
  await expect(row(2)).toHaveValue('花')
  await page.keyboard.press('Shift+Tab')
  await expect(row(1)).toBeFocused()
  await expect(row(1)).toHaveValue('天')
  await row(2).press('Tab')
  await expect(row(3)).toHaveCount(0)
  await button(page, '新增段落').click()
  await expect(row(3)).toBeFocused()
  await row(3).fill('好')
  await expect(source(page)).toHaveValue('!lyric("春","花") C4 R !lyric("天","开","好") D4')
})

test('无谱线速度词和力度单独或组合排版时共用基线和字级', async ({ page }) => {
  async function metrics(names: string[]) {
    await source(page).fill(names.map(name => '!symbol(' + name + ')').join(' '))
    await button(page, '应用谱码').click()
    const svg = page.locator('.symbol-strip .screen svg')
    await expect(svg.locator('text')).toHaveCount(names.length)
    return svg.evaluate(node => {
      const root = node as SVGSVGElement
      const box = root.viewBox.baseVal
      const middle = box.y + box.height / 2
      return Array.from(node.querySelectorAll('text'), text => {
        const y = text.getStartPositionOfChar(0).matrixTransform(text.getCTM()!).matrixTransform(root.getCTM()!.inverse()).y
        return { base: y - middle, size: parseFloat(getComputedStyle(text).fontSize), height: box.height }
      })
    })
  }
  const names = ['presto', 'allegro', 'mp', 'mf']
  const group = await metrics(names)
  for (const [i, name] of names.entries()) {
    const [single] = await metrics([name])
    expect(single.size).toEqual(group[i].size)
    expect(single.base).toBeCloseTo(group[i].base, 2)
    expect(single.base).toBeCloseTo(group[0].base, 2)
    expect(single.height).toBeCloseTo(group[0].height, 2)
  }
})

import { switchMode } from '../display'
import { expect, test, type Page } from '@playwright/test'
const b = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).first()
const code = (page: Page) => page.getByLabel('谱码内容')
const notes = (page: Page) => page.locator('.screen rect[data-note]')
async function apply(page: Page, s: string) {
  await code(page).fill(s)
  await b(page, '应用谱码').click()
  await expect(page.getByRole('alert')).toHaveCount(0)
}
test.beforeEach(async ({ page }) => {
  await page.goto('/playground/#editor')
  await page.getByRole('button', { name: '切换到软键盘' }).click()
  await expect(b(page, '分享与导出')).toBeEnabled()
  await b(page, '谱码').click()
})
test('三种视图的留白宽度按毫米计算，留空可填，提示不参与打印', async ({ page }) => {
  for (const view of ['staff', 'mixed', 'jianpu']) {
    const base = '[nota view=' + view + ',time=4/4] C4 D4 '
    const distance = () =>
      page.locator('.screen svg').evaluate(svg => {
        const events = svg.querySelectorAll<SVGRectElement>('rect[data-note]')
        const rect = (position: number) => events[position - 1].x.baseVal.value
        return (
          ((((rect(3) - rect(2)) * parseFloat(svg.getAttribute('width')!)) / (svg as SVGSVGElement).viewBox.baseVal.width) *
            25.4) /
          72
        )
      })
    await apply(page, base + 'E4 F4')
    const start = await distance()
    await apply(page, base + '!space(20mm) E4 F4')
    expect((await distance()) - start).toBeCloseTo(20, 1)
    await apply(page, base + '_/4 F4 | _ | G4/1 |]')
    await page.locator('.screen rect.blank-position').first().click()
    await b(page, view === 'staff' ? 'E4' : view === 'mixed' ? 'E4' : '3').click()
    await expect(code(page)).toHaveValue(base.replace('view=staff,','') + 'E4 F4 | _ | G4/1 |]')
    await expect(page.locator('.print rect[data-note]')).toHaveCount(0)
  }
})

test('独立选择同音声部和小节，不连续选音只改选中的事件', async ({ page }) => {
  await apply(page, '[nota time=3/4] !voice(a){C4 D4 E4 |]} !voice(b){C4 D4 E4 |]}')
  await b(page, '符号').click()
  await b(page, '谱表与声部').click()
  await b(page, '编辑声部 b').click()
  await b(page, '第 1 小节线').click()
  await b(page, '选中本小节').click()
  await expect(page.locator('rect.selected')).toHaveCount(3)
  await b(page, '符号').click()
  await b(page, '节奏与连线').click()
  await b(page, '全小节休止').click()
  await expect(code(page)).toHaveValue('[nota time=3/4] !voice(a){C4 D4 E4 |]} !voice(b){!barRest}')
  await b(page, '撤销').click()
  await notes(page).first().click()
  await notes(page)
    .last()
    .click({ modifiers: ['Control'] })
  await expect(page.locator('rect.selected')).toHaveCount(2)
  await b(page, '符号').click()
  await b(page, '力度').click()
  await b(page, 'pp').click()
  await expect(code(page)).toHaveValue('[nota time=3/4] !voice(a){C4 D4 E4 |]} !voice(b){!pp C4 D4 !pp E4}')
})

test('修改小节内谱号与和弦中的单音', async ({ page }) => {
  await apply(page, '[nota time=4/4] <C4 E4 G4> D4 !toClef(bass) G3 C3')
  await b(page, '更改曲中谱号').click()
  await b(page, '中音谱号').click()
  await expect(code(page)).toHaveValue(/!toClef\(alto\)/)
  await notes(page).first().click()
  await b(page, '符号').click()
  await b(page, '音符').click()
  await b(page, '删除和弦音 E4').click()
  await expect(code(page)).toHaveValue(/<C4 G4>/)
  await b(page, '重升').click()
  await expect(code(page)).toHaveValue(/<C4 G##4>/)
  await b(page, '选择和弦音 C4').click()
  await b(page, '降').click()
  await b(page, '一百二十八分音符').click()
  await b(page, '斜框符头').click()
  await expect(code(page)).toHaveValue(/!head\(slash\) <Cb4 G##4>\/128/)
  await page.keyboard.press('Escape')
  await expect(b(page, '符号')).toBeVisible()
})

test('每行谱号只修改对应谱表，低音谱表上的和弦可单独拖动中间音', async ({ page }) => {
  const src = '[nota time=4/4] !staff(u,treble){C5/1} !staff(l,bass){<C3 E3 G3>/1}'
  await apply(page, src)
  await page.getByRole('button', { name: '选择谱号', exact: true }).last().click()
  await expect(b(page, '低音谱号')).toHaveAttribute('aria-pressed', 'true')
  await b(page, '次中音谱号').click()
  await expect(code(page)).toHaveValue(src.replace('bass', 'tenor'))
  await b(page, '撤销').click()
  await b(page, '符号').click()
  await b(page, '谱表与声部').click()
  await b(page, '编辑声部 l').click()
  const target = (await notes(page).first().boundingBox())!
  const x = target.x + target.width / 2
  const y = target.y + target.height / 2
  const lines = page.locator('.screen line[stroke-width="1"]')
  const gap = (await lines.nth(6).boundingBox())!.y - (await lines.nth(5).boundingBox())!.y
  await page.mouse.move(x, y)
  await page.mouse.down()
  await page.mouse.move(x, y - gap / 2, { steps: 4 })
  await page.mouse.up()
  await expect(code(page)).toHaveValue(src.replace('E3', 'F3'))
})

test('同谱表两个声部合并的多小节休止可分声部点选', async ({ page }) => {
  await apply(page, '[nota time=4/4] !voice(a){!multiRest(2) | G4/1 |]} !voice(b){!multiRest(2) | A4/1 |]}')
  await b(page, '符号').click()
  await b(page, '谱表与声部').click()
  await b(page, '编辑声部 b').click()
  await notes(page).first().click()
  await b(page, '符号').click()
  await b(page, '节奏与连线').click()
  await b(page, '全小节休止').click()
  await expect(code(page)).toHaveValue('[nota time=4/4] !voice(a){!multiRest(2) | G4/1 |]} !voice(b){!barRest | !barRest | A4/1}')
})

test('未满的三连音能接着录入，也能把已经写在组外的第三音补入', async ({ page }) => {
  const base = '[nota view=mixed,time=4/4] '
  const group = '!triplet{C4/8 C4/8 D4/8}'
  await apply(page, base + '!triplet{C4/8 C4/8} R/8 G4')
  const staff = page.locator('.screen rect[data-layer="staff"]')
  await staff.nth(1).click()
  await b(page, '连续录入').click()
  await b(page, 'D4').click()
  await expect(code(page)).toHaveValue(base + group + ' R/8 G4')
  await b(page, 'E4').click()
  await expect(code(page)).toHaveValue(base + group + ' E4/8 R/8 G4')
  await apply(page, base + '!triplet{C4/8 C4/8} D4/8 R/8 G4')
  await staff.nth(2).click()
  await b(page, '符号').click()
  await b(page, '连音组').click()
  await b(page, '补入连音组').click()
  await expect(code(page)).toHaveValue(base + group + ' R/8 G4')
  await b(page, '撤销').click()
  await expect(code(page)).toHaveValue(base + '!triplet{C4/8 C4/8} D4/8 R/8 G4')
})

test('曲中转为 E 小调后，数字 1、6、7 仍对应 G、E、F♯，切换视图保留键面音区', async ({ page }) => {
  await apply(page, '[nota view=mixed,key=G,time=4/4] G4/1 | !toKey(Em) B4')
  await expect(page.locator('.screen svg').first()).toContainText('转6=E')
  await notes(page).last().click()
  await page.keyboard.type('n167')
  await expect(code(page)).toHaveValue(/!toKey\(Em\) B4 G4 E5 F#5$/)
  await switchMode(page, '简谱')
  await expect(page.locator('.screen svg').first()).toContainText('转6=E')
  await page.keyboard.type('16')
  await expect(code(page)).toHaveValue(/G4 E5 F#5 \| G4 E5$/)
  await switchMode(page, '五线谱')
  await b(page, '升高八度').click()
  await b(page, '降号').click()
  await b(page, '♭C5').hover()
  await expect(page.getByRole('tooltip').locator('kbd')).toHaveText('C')
  await page.keyboard.press('c')
  await expect(code(page)).toHaveValue(/Cb5$/)
})

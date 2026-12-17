import { expect, test } from '@playwright/test'
import { readFile } from 'node:fs/promises'

test('转换失败或取消不改当前乐谱，确认后可另存并下载 MXL', async ({ page }) => {
  await page.goto('/playground/#editor')
  const click = (name: string) => page.getByRole('button', { name, exact: true }).click()
  await click('谱码')
  const field = page.getByLabel('谱码内容')
  const original = await field.inputValue()
  await click('打开乐谱')
  await page.getByLabel('粘贴格式').selectOption('abc')
  const paste = page.getByLabel('或粘贴 ABC')
  await paste.fill('K:C\nC ?')
  await click('打开谱码')
  await expect(page.getByRole('alert')).toContainText('第 2 行')
  await paste.fill('M:4/4\nK:C\n!unknown!C2 D2 E2 F2|]')
  await click('打开谱码')
  await expect(page.getByText('转换警告')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(field).toHaveValue(original)
  await click('打开乐谱')
  const input = page.getByRole('dialog', { name: '打开乐谱' }).locator('input[type=file]')
  await input.setInputFiles({
    name: '小曲.txt',
    mimeType: 'text/plain',
    buffer: Buffer.from('D:C\nP:4/4\nJ:80 欢快地\nU:unknown\nQ:1 2 3 4 ||'),
  })
  await click('继续导入')
  await expect(field).toHaveValue(/C4 D4 E4 F4/)
  await click('分享与导出')
  await page.getByLabel('导出格式').selectOption('mxl')
  const download = page.waitForEvent('download')
  await click('转换并下载')
  const file = await download
  expect(file.suggestedFilename()).toMatch(/\.mxl$/)
  const data = await readFile(await file.path())
  expect(data.subarray(0, 2).toString()).toBe('PK')
  await click('打开乐谱')
  await input.setInputFiles({ name: '回读.mxl', mimeType: 'application/octet-stream', buffer: data })
  await expect(page.getByRole('dialog', { name: '打开乐谱' })).toBeHidden()
  await expect(field).toHaveValue(/C4 D4 E4 F4/)
})

test('导入 MusicXML 后导出并重开谱码，仍保留分部、编号、隐藏休止和歌词属性', async ({ page }) => {
  await page.goto('/playground/#editor')
  const click = (name: string) => page.getByRole('button', { name, exact: true }).click()
  await click('谱码')
  await click('打开乐谱')
  const dialog = page.getByRole('dialog', { name: '打开乐谱' })
  await dialog.locator('input[type=file]').setInputFiles({
    name: '独唱.musicxml',
    mimeType: 'application/xml',
    buffer: Buffer.from(`<score-partwise version="4.0">
      <defaults>
        <scaling><millimeters>7</millimeters><tenths>40</tenths></scaling>
        <page-layout><page-height>845.71</page-height><page-width>1200</page-width></page-layout>
        <lyric-font font-family="KaiTi" font-size="14"/>
      </defaults>
      <part-list><score-part id="P1"><part-name>独唱</part-name></score-part></part-list>
      <part id="P1"><measure number="A1">
        <attributes><divisions>1</divisions><time><beats>2</beats><beat-type>4</beat-type></time></attributes>
        <note print-object="no"><rest/><duration>1</duration><type>quarter</type></note>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type>
          <lyric><syllabic>begin</syllabic><text>春</text></lyric></note>
      </measure></part></score-partwise>`),
  })
  await expect(dialog).toBeHidden()
  const field = page.getByLabel('谱码内容')
  await expect(field).toHaveValue(/!part\("独唱"\).*!barNumber\("A1"\).*!hidden R.*!lyric\("春",position=begin\)/)
  await expect(field).toHaveValue(/lyricFont=\("KaiTi",14pt\)/)
  await expect(field).toHaveValue(/paper=A5,orientation=landscape/)
  const source = await field.inputValue()
  await click('分享与导出')
  const pending = page.waitForEvent('download')
  await page.getByRole('button', { name: /下载乐谱文件/ }).click()
  const file = await pending
  await page.reload()
  await click('打开乐谱')
  await dialog.locator('input[type=file]').setInputFiles({ name: file.suggestedFilename(), mimeType: 'text/plain', buffer: await readFile(await file.path()) })
  await expect(dialog).toBeHidden()
  await expect(page.locator('.screen svg[data-paper="A5"] text[font-family="KaiTi"]').filter({hasText:'春'})).toBeVisible()
  if (!(await field.isVisible())) await click('谱码')
  await expect(field).toHaveValue(source)
})

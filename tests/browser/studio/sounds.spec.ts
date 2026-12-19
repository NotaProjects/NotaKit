import { expect, test, type Page } from '@playwright/test'
import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { join } from 'node:path'

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })

// 生成包含外部 WAV 的微型音源，避免依赖开发机安装的音色库。
async function fixture(dir: string) {
  await mkdir(join(dir, 'Samples'), { recursive: true })
  const wav = Buffer.alloc(44 + 44100)
  wav.write('RIFF')
  wav.writeUInt32LE(wav.length - 8, 4)
  wav.write('WAVEfmt ', 8)
  wav.writeUInt32LE(16, 16)
  wav.writeUInt16LE(1, 20)
  wav.writeUInt16LE(1, 22)
  wav.writeUInt32LE(44100, 24)
  wav.writeUInt32LE(88200, 28)
  wav.writeUInt16LE(2, 32)
  wav.writeUInt16LE(16, 34)
  wav.write('data', 36)
  wav.writeUInt32LE(44100, 40)
  for (let i = 0; i < 22050; i++) wav.writeInt16LE(Math.round(16000 * Math.sin(i * 2 * Math.PI * 440 / 44100)), 44 + 2 * i)
  await writeFile(join(dir, 'Samples', 'tone.wav'), wav)
  await writeFile(join(dir, 'tone.sfz'), '<region> sample=Samples/tone.wav lokey=36 hikey=90 pitch_keycenter=60')
}

test('导入 SFZ 后声部与节拍器共享音源，离线重开可复用，移除后恢复内置', async ({ page, context }, info) => {
  const requests: string[] = []
  context.on('request', request => { if (request.url().includes('polyphone')) requests.push(request.url()) })
  const dialog = page.getByRole('dialog')
  const open = async () => {
    await button(page, '打开示例 溪边小曲').click()
    await button(page, '播放设置').click()
    await button(page, '音源与混音').click()
    await expect(dialog.getByRole('status')).toHaveCount(0)
  }
  const dir = info.outputPath('instrument')
  await fixture(dir)
  await page.goto('/studio/')
  await page.evaluate(async () => { await navigator.serviceWorker.ready })
  await expect.poll(() => page.evaluate(() => !!navigator.serviceWorker.controller)).toBe(true)
  await open()
  expect(requests).toEqual([])
  await dialog.locator('[webkitdirectory]').setInputFiles(dir)
  const bank = 'instrument/tone.sfz'
  await expect(dialog.getByText(bank, { exact: false }).filter({ visible: true }).first()).toBeVisible()
  const click = dialog.getByLabel('节拍器与预备拍 音源')
  await click.selectOption({ label: bank })
  await dialog.getByLabel('强拍').fill('60')
  await dialog.getByLabel('弱拍').fill('72')
  await button(page, '关闭').click()
  await button(page, '导出音频').click()
  await dialog.getByLabel('文件格式').selectOption('wav')
  await dialog.getByLabel('预备拍').selectOption({ index: 1 })
  const download = page.waitForEvent('download')
  await button(page, '下载').click()
  const wav = await readFile(await (await download).path())
  // 首拍使用原音高，采样率 44.1 kHz，前 0.2 秒约 88 次上行过零。
  let crossings = 0
  for (let i = 44; i < 44 + 8820 * 4; i += 4)
    if (wav.readInt16LE(i) < 0 && wav.readInt16LE(i + 4) >= 0) crossings++
  expect(crossings).toBeGreaterThan(80)
  expect(crossings).toBeLessThan(94)
  await context.setOffline(true)
  await page.reload()
  await open()
  const voice = dialog.getByRole('combobox', { name: /1 · .* 音源/ }).first()
  await voice.selectOption({ label: bank })
  await dialog.getByTitle('试听声部首音').first().click()
  await expect(dialog.getByRole('status')).toHaveCount(0)
  await expect(dialog.getByRole('alert')).toHaveCount(0)
  await button(page, '删除 ' + bank).click()
  await button(page, '删除并恢复内置').click()
  await expect(voice).toHaveValue('')
  await expect(voice.getByRole('option')).toHaveCount(1)
})

test('结构面板修改乐器，随谱保存，音源映射留在本机', async ({ page }, info) => {
  await page.addInitScript(() => Object.assign(window, { showOpenFilePicker: undefined, showSaveFilePicker: undefined }))
  const open = async (name: string, buffer: Buffer) => {
    await page.goto('/studio/')
    const chooser = page.waitForEvent('filechooser')
    await button(page, '文件').click()
    await page.getByRole('menuitem', { name: '打开乐谱' }).click()
    await (await chooser).setFiles({ name, buffer, mimeType: 'text/plain' })
    await expect(page).toHaveTitle('试奏 · Nota Studio')
    await button(page, '结构').click()
  }
  await open('试奏.nota', Buffer.from('[nota title="试奏"] !part("弦乐"){!voice(a){C4/1} !voice(b){D4/1}}'))
  const part = page.getByLabel('弦乐 乐器', { exact: true })
  const voice = page.getByLabel(/b 乐器$/)
  await part.selectOption('violin')
  await voice.selectOption('cello')
  const download = page.waitForEvent('download')
  await page.keyboard.press('Meta+s')
  await button(page, '下载').click()
  const data = await readFile(await (await download).path())
  expect(JSON.parse(data.toString()).body.Music.parts[0]).toMatchObject({
    instrument: 'violin', voices: [{ name: 'a' }, { name: 'b', instrument: 'cello' }],
  })
  const mixer = async () => {
    await button(page, '播放设置').click()
    await button(page, '音源与混音').click()
  }
  await mixer()
  const dir = info.outputPath('instrument')
  await fixture(dir)
  const dialog = page.getByRole('dialog')
  await dialog.locator('[webkitdirectory]').setInputFiles(dir)
  const bank = dialog.getByLabel('1 · a 音源')
  await bank.selectOption({ label: 'instrument/tone.sfz' })
  await button(page, '设为本机默认').click()
  await open('试奏.notascore', data)
  await expect(part).toHaveValue('violin')
  await expect(voice).toHaveValue('cello')
  await mixer()
  await expect(bank.locator('option:checked')).toHaveText('instrument/tone.sfz')
  await expect(dialog.getByLabel('2 · b 音源')).toHaveValue('')
})

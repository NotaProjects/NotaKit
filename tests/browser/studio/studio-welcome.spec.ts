import { resolve } from 'node:path'
import { expect, test, type Page } from '@playwright/test'

const welcome = (page: Page) => page.getByRole('main', { name: '欢迎页' })
const file = (page: Page, name: string) => welcome(page).getByRole('button', { name, exact: true })
async function closeScore(page: Page) {
  await page.getByRole('button', { name: '文件', exact: true }).click()
  await page.getByRole('menuitem', { name: '关闭乐谱' }).click()
}

test('新建四种空谱时光标跟随谱首，录入后跟随音符', async ({ page }) => {
  for (const mode of ['简五对照', '五线谱', '单线谱', '简谱']) {
    await page.goto('/studio/')
    await file(page, mode).click()
    const caret = page.locator('.desk .caret')
    // SVG 竖线本身宽度为零，通过描边显示，直接测量线段。
    await expect(caret).toHaveCount(1)
    const time = page.getByRole('button', { name: '选择拍号' }).first()
    const signature = (await time.boundingBox())!
    const start = (await caret.boundingBox())!
    expect(start.height).toBeGreaterThan(0)
    if (mode === '简谱') {
      expect(start.y).toBeGreaterThan(signature.y)
      expect(start.y - signature.y).toBeLessThan(60)
    } else {
      expect(start.x).toBeGreaterThan(signature.x + signature.width)
      expect(start.x - signature.x).toBeLessThan(100)
      expect(Math.abs(start.y + start.height / 2 - signature.y - signature.height / 2)).toBeLessThan(5)
    }
    await page.keyboard.press('0')
    const rest = page.locator(mode === '简谱' ? '.desk rect[data-layer=number]' : '.desk rect[data-layer=staff]').first()
    await expect(rest).toBeVisible()
    const note = (await rest.boundingBox())!
    const next = (await caret.boundingBox())!
    expect(next.x).toBeGreaterThan(note.x)
    expect(Math.abs(next.y + next.height / 2 - note.y - note.height / 2)).toBeLessThan(5)
    await closeScore(page)
    await page.getByRole('alertdialog').getByRole('button', { name: '放弃修改' }).click()
  }
})

test('欢迎页单键新建、打开和导入，工作区快捷键避开谱面录入与文字输入', async ({ page }) => {
  await page.addInitScript(() => Object.assign(window, { showOpenFilePicker: undefined }))
  const picker = page.waitForEvent('filechooser')
  await page.goto('/studio/')
  await expect(welcome(page)).toBeVisible()
  await page.keyboard.press('i')
  await expect(page.getByRole('dialog', { name: '导入乐谱' })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toBeHidden()
  await page.keyboard.press('o')
  await (await picker).setFiles([])
  await page.keyboard.press('n')
  const title = page.getByRole('dialog', { name: '新建乐谱' }).getByLabel('标题')
  await title.pressSequentially('Noi')
  await title.press('Enter')
  await expect(page).toHaveTitle('Noi · Nota Studio')
  await page.keyboard.press('n')
  await expect(page.getByRole('dialog')).toBeHidden()
  await page.keyboard.press('Control+n')
  await expect(title).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toBeHidden()
  await page.keyboard.press('Meta+i')
  await expect(page.getByRole('dialog', { name: '导入乐谱' })).toBeVisible()
})

test('浏览器后退可取消，返回按钮和换谱不堆叠多余历史', async ({ page }) => {
  await page.goto('/')
  await page.goto('/studio/')
  await file(page, '打开示例 溪边小曲').click()
  await page.keyboard.press('Control+n')
  await page.getByRole('button', { name: '创建' }).click()
  await expect(page.getByRole('img', { name: '未保存' })).toBeHidden()
  await page.keyboard.press('1')
  await expect(page.getByRole('img', { name: '未保存' })).toBeVisible()
  await page.goBack()
  await page.getByRole('alertdialog').getByRole('button', { name: '取消' }).click()
  await expect(page.getByRole('img', { name: '未保存' })).toBeVisible()
  await page.goBack()
  await page.getByRole('alertdialog').getByRole('button', { name: '放弃修改' }).click()
  await expect(welcome(page)).toBeVisible()
  await file(page, '打开示例 溪边小曲').click()
  await page.getByRole('button', { name: '返回欢迎页' }).click()
  await expect(welcome(page)).toBeVisible()
  await page.goBack()
  await expect(page).toHaveURL(/:\d+\/$/)
})

test('从欢迎页进入录入，取消关闭保留修改，确认后清空会话', async ({ page }) => {
  await page.goto('/studio/')
  await file(page, '五线谱').click()
  await expect(page.getByRole('application')).toBeVisible()
  await page.keyboard.press('c')
  const staff = page.locator('rect[data-layer=staff]')
  await expect(staff).toHaveCount(1)
  await closeScore(page)
  const confirm = page.getByRole('alertdialog', { name: '乐谱尚未保存' })
  await expect(confirm).toContainText('未命名乐谱')
  await expect(confirm.getByRole('button', { name: '取消' })).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(confirm).toBeHidden()
  await expect(page.getByRole('application')).toBeFocused()
  await expect(staff).toHaveCount(1)
  await closeScore(page)
  await page.getByRole('alertdialog').getByRole('button', { name: '放弃修改' }).click()
  await expect(welcome(page)).toBeVisible()
  await expect(page).toHaveTitle('Nota Studio')
  await file(page, '打开示例 溪边小曲').click()
  await expect(staff.first()).toBeVisible()
  await expect(page).toHaveTitle('溪边小曲 · Nota Studio')
  await expect(page.getByRole('button', { name: '撤销', exact: true })).toBeDisabled()
  await closeScore(page)
  await expect(welcome(page)).toContainText('暂无最近打开的乐谱')
})

test('完整示例可从欢迎页和文件菜单打开，第一页起始位置完整，可播放并切换作品', async ({ page }) => {
  await page.goto('/studio/')
  await file(page, '打开示例 柏树 · 第五首').click()
  await expect(page).toHaveTitle('柏树 · 第五首 · Nota Studio')
  await expect(page.getByRole('contentinfo')).toContainText('33 小节')
  await expect(page.locator('.desk rect[data-layer=staff]').first()).toBeInViewport()
  await page.getByRole('button', { name: '播放', exact: true }).click()
  await expect(page.locator('.nk-playhead')).toBeInViewport()
  await page.getByRole('button', { name: '文件', exact: true }).click()
  await page.getByRole('menuitem', { name: '打开示例' }).click()
  await page.getByRole('button', { name: '打开示例 小星星变奏曲' }).click()
  await expect(page).toHaveTitle('小星星变奏曲 · Nota Studio')
  await expect(page.getByRole('button', { name: '下一页' })).toBeEnabled()
  await expect(page.locator('.nk-playhead')).toHaveCount(0)
  await expect(page.getByRole('button', { name: '撤销', exact: true })).toBeDisabled()
})

async function dragScore(page: Page) {
  const dataTransfer = await page.evaluateHandle(() => {
    const data = new DataTransfer()
    data.items.add(new File(['[nota title="随想曲",view=staff] C4 D4 E4 F4 |'], '随想曲.nota'))
    return data
  })
  const target = page.getByRole('main')
  await target.dispatchEvent('dragover', { dataTransfer })
  await expect(page.getByText(/^松开以/)).toBeVisible()
  await target.dispatchEvent('drop', { dataTransfer })
  await dataTransfer.dispose()
}

test('欢迎页拖入就地打开，编辑时拖入用独立窗口，保留文件句柄和原谱的撤销记录', async ({ page }) => {
  await page.goto('/studio/')
  await dragScore(page)
  await expect(page).toHaveTitle('随想曲 · Nota Studio')
  await page.locator('.desk rect[data-layer=staff]').first().click()
  await page.keyboard.press('ArrowUp')
  const dirty = page.getByRole('img', { name: '未保存' })
  await expect(dirty).toBeVisible()

  // 用 Chrome 的系统文件拖放路径，验证真实文件句柄能随文件传入新窗口。
  const session = await page.context().newCDPSession(page)
  const data = { items: [], files: [resolve('studio/src/examples/cypresses-5.notascore')], dragOperationsMask: 1 }
  const popup = page.waitForEvent('popup')
  for (const type of ['dragEnter', 'dragOver', 'drop'] as const) {
    await session.send('Input.dispatchDragEvent', { type, data, x: 560, y: 320 })
    if (type === 'dragOver') await expect(page.getByText('松开以在新窗口打开乐谱')).toBeVisible()
  }
  const other = await popup
  await expect(other).toHaveTitle('柏树 · 第五首 · Nota Studio')
  await expect(other).toHaveURL(/\/studio\/$/)
  await other.getByRole('button', { name: '文件', exact: true }).click()
  await expect(other.getByRole('menuitem', { name: /^保存/ })).toBeEnabled()
  await other.close()
  await expect(page).toHaveTitle('随想曲 · Nota Studio')
  await expect(dirty).toBeVisible()
  await page.getByRole('button', { name: '撤销', exact: true }).click()
  await expect(dirty).toBeHidden()
})

test('拖入时浏览器拦截弹窗可取消或点击重试，不在原窗口换谱', async ({ page }) => {
  await page.goto('/studio/')
  await file(page, '打开示例 溪边小曲').click()
  await page.evaluate(() => {
    const open = window.open.bind(window)
    let blocked = 2
    window.open = (...args) => blocked-- > 0 ? null : open(...args)
  })
  await dragScore(page)
  const dialog = page.getByRole('dialog', { name: '在新窗口打开乐谱' })
  await expect(dialog).toContainText('随想曲.nota')
  await dialog.getByRole('button', { name: '取消' }).click()
  await expect(page).toHaveTitle('溪边小曲 · Nota Studio')
  await dragScore(page)
  const popup = page.waitForEvent('popup')
  await dialog.getByRole('button', { name: '在新窗口打开' }).click()
  await expect(await popup).toHaveTitle('随想曲 · Nota Studio')
  await expect(dialog).toBeHidden()
  await expect(page).toHaveTitle('溪边小曲 · Nota Studio')
})

test('最近打开只持久化句柄，点击再授权并读取磁盘，失败不丢失当前状态', async ({ page }) => {
  await page.goto('/studio/')
  await expect(welcome(page)).toBeVisible()
  // 用测试源的隔离文件替代系统选择器。句柄序列化、权限、文件内容读取均经浏览器。
  await page.evaluate(async () => {
    const root = await navigator.storage.getDirectory()
    const handle = await root.getFileHandle('练习.nota', { create: true })
    const writer = await handle.createWritable()
    await writer.write('[nota title="原稿"] C4 D4 E4 F4 |')
    await writer.close()
    Object.assign(window, { showOpenFilePicker: async () => [handle] })
  })
  await page.keyboard.press('Control+o')
  await expect(page).toHaveTitle('原稿 · Nota Studio')
  await closeScore(page)
  const entry = file(page, '练习.nota')
  await expect(entry).toBeVisible()
  await page.evaluate(async () => {
    const root = await navigator.storage.getDirectory()
    const handle = await root.getFileHandle('练习.nota')
    const writer = await handle.createWritable()
    await writer.write('[nota title="磁盘新稿"] G4 D4 E4 F4 |')
    await writer.close()
  })
  await page.addInitScript(() => {
    const read = FileSystemFileHandle.prototype.getFile
    FileSystemFileHandle.prototype.getFile = function () {
      document.body.dataset.read = 'yes'
      return read.call(this)
    }
  })
  await page.reload()
  await expect(entry).toBeVisible()
  expect(await page.evaluate(() => document.body.dataset.read)).toBeUndefined()
  await page.evaluate(() => {
    Object.assign(FileSystemFileHandle.prototype, { requestPermission: async () => 'denied' })
  })
  await entry.click()
  await expect(page.getByRole('status')).toContainText('未获读取权限')
  await page.reload()
  await entry.click()
  await expect(page).toHaveTitle('磁盘新稿 · Nota Studio')
  await closeScore(page)
  await expect(entry).toHaveCount(1)
  await page.evaluate(async () => (await navigator.storage.getDirectory()).removeEntry('练习.nota'))
  await entry.click()
  await expect(page.getByRole('status')).toContainText('找不到原文件')
  await expect(entry).toHaveCount(0)
})

test('另存后按句柄区分同名文件，移除和清空记录不影响文件', async ({ page }) => {
  await page.goto('/studio/')
  await file(page, '打开示例 溪边小曲').click()
  await page.evaluate(async () => {
    const root = await navigator.storage.getDirectory()
    const handles = await Promise.all(['甲', '乙'].map(async folder => {
      const dir = await root.getDirectoryHandle(folder, { create: true })
      return dir.getFileHandle('同名.notascore', { create: true })
    }))
    Object.assign(window, { showSaveFilePicker: async () => handles.shift() })
  })
  for (let i = 0; i < 2; i++) {
    await page.keyboard.press('Control+Shift+s')
    await page.getByRole('button', { name: '选择位置…' }).click()
    await expect(page.getByRole('dialog')).toBeHidden()
  }
  await closeScore(page)
  const entries = file(page, '同名.notascore')
  await expect(entries).toHaveCount(2)
  await welcome(page).getByRole('button', { name: /从最近打开移除/ }).first().click()
  await expect(entries).toHaveCount(1)
  await file(page, '清空列表').click()
  await expect(entries).toHaveCount(0)
  await page.reload()
  await expect(welcome(page)).toContainText('暂无最近打开的乐谱')
  expect(await page.evaluate(async () => {
    const root = await navigator.storage.getDirectory()
    const dir = await root.getDirectoryHandle('甲')
    return JSON.parse(await (await (await dir.getFileHandle('同名.notascore')).getFile()).text()).title
  })).toBe('溪边小曲')
})

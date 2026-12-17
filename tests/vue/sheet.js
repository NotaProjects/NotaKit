import { createApp, h, ref } from 'vue'
import { NotaView } from '../../.generated/vue/view.js'
import '../../.generated/vue/view.css'

const symbol = { view: 'Staff', print: { hide: [] }, body: { Symbols: [{ id: 1, args: ['ff'] }] } }
const first = ref('C4')
window.sheet = { first, layouts: 0 }
createApp({
  render: () => Array.from({ length: 50 }, (_, i) => h(NotaView, {
    source: i === 0 ? first.value : i % 2 ? structuredClone(symbol) : 'C4 D4 E4 F4',
    onLayout: () => window.sheet.layouts++,
  })),
}).mount('#app')

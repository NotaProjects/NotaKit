import { createApp } from 'vue'
import '@notakit/vue/style.css'
import Studio from './App.vue'
import './studio.css'
import { updateBeforeStart } from './services/startup'

async function start() {
  const label = document.querySelector<HTMLElement>('#splash [role=status]')!
  if (await updateBeforeStart(label)) {
    location.reload()
    return
  }
  createApp(Studio).mount('#studio')
}

void start()

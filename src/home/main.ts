import { createApp } from 'vue'
import '@notakit/vue/style.css'
import Home from './Home.vue'
import './home.css'

// 旧版文档直接链接到根路径下的演示。
if (['#exam', '#floating', '#headless', '#view'].includes(location.hash)) {
  location.replace('./playground/' + location.search + location.hash)
} else {
  createApp(Home).mount('#app')
}

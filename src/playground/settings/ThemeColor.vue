<script setup lang="ts">
import { isHexColor } from './theme'

const theme = defineModel<string>({ required: true })
function update(event: Event) {
  const value = (event.target as HTMLInputElement).value.trim()
  if (isHexColor(value)) theme.value = value
}
</script>

<template>
  <div class="theme-color">
    <input type="color" v-model="theme" aria-label="选择颜色" title="选择颜色" />
    <input type="text" aria-label="界面配色" title="六位十六进制色号，如 #2463dc" spellcheck="false"
      :value="theme" @input="update" @blur="($event.target as HTMLInputElement).value = theme" />
  </div>
</template>

<style scoped>
.theme-color { display: flex; align-items: center; gap: 6px; min-width: 0; min-height: 32px;
  padding: 0 6px; border: 1px solid var(--nk-line); border-radius: 5px; background: white; }
.theme-color:focus-within { outline: 2px solid var(--nk-accent); }
input { border: none; padding: 0; background: transparent; color: inherit; font: inherit; }
input[type=color] { width: 24px; height: 26px; cursor: pointer; }
input[type=text] { width: 8ch; min-width: 0; flex: 1; font-family: monospace; }
</style>

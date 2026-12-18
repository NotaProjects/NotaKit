<script setup lang="ts">
import MeterInput from './MeterInput.vue'
import ToolControl from '../ToolControl.vue'
import { sanban, timeDigits } from '../glyphs/glyphs'

const props = defineProps<{ current?: string; local: boolean; preview?: boolean }>()
defineEmits<{ choose: [value: string] }>()
const common = ['2/4', '3/4', '4/4', '3/8', '6/8']
const custom = props.current && props.current !== 'free' && !common.includes(props.current) ? props.current : ''
</script>

<template>
  <div class="meter-choices" :class="{ local }">
    <div class="meters" :class="{ initial: !local }">
      <button v-for="t in common" :key="t" :aria-label="t" :aria-pressed="current === t" @click="$emit('choose', t)">
        <svg viewBox="0 0 52 44" aria-hidden="true">
          <text v-for="(p, i) in t.split('/')" :key="i" x="26" :y="i === 0 ? 13 : 31" text-anchor="middle"
            font-family="Bravura" font-size="34">{{ timeDigits(p) }}</text>
        </svg>
      </button>
      <ToolControl label="自由拍" hint="散拍（自由拍）" :aria-pressed="current === 'free'" @click="$emit('choose', 'free')">
        <svg viewBox="0 0 23 46" aria-hidden="true">
          <path :d="sanban" transform="translate(0 3)" />
        </svg>
      </ToolControl>
      <ToolControl v-if="!local" class="no-meter" label="无拍号" :aria-pressed="!current" @click="$emit('choose', '')">
        <span class="empty">∅</span>
      </ToolControl>
    </div>
    <MeterInput :value="custom" :preview="preview" @choose="$emit('choose', $event)" />
  </div>
</template>

<style scoped>
.meter-choices { --presets:258px; display:grid; grid-template-columns:min(var(--presets), 100% - 116px) minmax(0,1fr); gap:10px; padding-block:6px }
.meter-choices.local { --presets:192px }
.meters { display:grid; gap:6px; grid-template-columns:repeat(3,minmax(0,1fr)); grid-template-rows:repeat(2,60px) }
.meters.initial { grid-template-columns:repeat(4,minmax(0,1fr)) }
.meters :deep(button) { height:100%; padding:0; background:var(--nk-surface) }
.meters :deep(.no-meter) { grid-area:1 / 4 / 3 / 5; align-self:center; height:60px }
.empty { font: 28px system-ui }
.meters :deep(button svg) { width:100%; max-width:52px; height:44px; fill:currentColor }
@container (max-width:375px) {
  .meter-choices { gap:6px }
  .meters { gap:4px }
}
</style>

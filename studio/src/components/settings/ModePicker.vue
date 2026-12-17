<script setup lang="ts">
import { useId } from 'vue'
import { modes } from '../../composables/workspace'

type Mode = keyof typeof modes
defineProps<{ mode?: string }>()
const emit = defineEmits<{ select: [mode: Mode] }>()
const id = useId()
const hints = {
  mixed: '上方简谱，下方五线谱，选音同步',
  staff: '用五线谱表示音高和节奏',
  jianpu: '用数字 1–7 表示音级',
  single: '用单线谱记录节奏',
}
</script>

<template>
  <div class="modes" role="group" aria-label="谱式">
    <div class="choice" v-for="(label, key) in modes" :key="key">
      <button type="button" :aria-pressed="mode === key" :aria-describedby="id + key" @click="emit('select', key)">
        <svg viewBox="0 0 42 32" aria-hidden="true">
          <g v-if="key === 'jianpu' || key === 'mixed'" text-anchor="middle" font-family="NotaTinos, 'Times New Roman', serif" font-weight="bold"
            :font-size="key === 'mixed' ? 12 : 17">
            <text v-for="(n, i) in [3, 5, 6]" :key="n" :x="7 + i * 13" :y="key === 'mixed' ? 10 : 22">{{ n }}</text>
          </g>
          <g v-if="key === 'mixed' || key === 'staff'" :transform="key === 'mixed' ? 'translate(0 12)' : 'translate(0 6)'">
            <path d="M1 3H41 M1 6.5H41 M1 10H41 M1 13.5H41 M1 17H41" stroke="currentColor" stroke-width=".8" opacity=".7" />
            <g v-for="(y, i) in [17, 13.5, 11.75]" :key="i" :transform="'translate(' + (7 + i * 13) + ' ' + y + ')'">
              <ellipse rx="2.7" ry="1.8" transform="rotate(-22)" />
              <path d="M2 -.5v-10h1v10Z" />
            </g>
          </g>
          <g v-if="key === 'single'" stroke="currentColor">
            <path d="M1 21H41" opacity=".7" />
            <path d="M10 21V8 M23 21V8H36V21 M23 9H36" stroke-width="1.5" fill="none" />
            <path v-for="x in [7,20,33]" :key="x" :transform="'translate(' + x + ' 21)'" d="M-3-3l6 6m0-6-6 6" stroke-width="1.8" />
          </g>
        </svg>
        {{ label }}
      </button>
      <span role="tooltip" :id="id + key">{{ hints[key] }}</span>
    </div>
  </div>
</template>

<style scoped>
.choice { position: relative; flex: 1 }
.choice button { width: 100%; height: 46px; gap: 9px }
.choice button > svg:not(.lucide) { flex: none; width: 39px; height: 30px; overflow: visible }
.choice text { font-variant-numeric: lining-nums tabular-nums }
[role="tooltip"] {
  position: absolute; top: calc(100% + 5px); left: 50%; transform: translateX(-50%); z-index: 3;
  visibility: hidden; pointer-events: none; white-space: nowrap; font-size: 13px; color: #19202a;
  background: var(--text); padding: 6px 10px; border-radius: 4px; box-shadow: 0 2px 8px #0004;
}
.choice:first-child [role="tooltip"] { left: 0; transform: none }
.choice:last-child [role="tooltip"] { left: auto; right: 0; transform: none }
button:hover + [role="tooltip"] { visibility: visible; transition: visibility 0s .35s }
button:focus-visible + [role="tooltip"] { visibility: visible; transition: none }
</style>

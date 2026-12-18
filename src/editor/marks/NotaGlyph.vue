<script setup lang="ts">
import { Baseline } from '@lucide/vue'
import { dynamics, ornaments } from '../api'
import { symbolGlyphs } from '../symbols/palette'
import { timeDigits } from '../controls/glyphs/glyphs'
import TupletIcon from '../controls/glyphs/TupletIcon.vue'
import DynamicGlyph from '../controls/glyphs/DynamicGlyph.vue'

defineProps<{ name: string; size?: number }>()

// 指定尺寸时，字形按谱字高度缩放，连音组和图标按方形按钮的边长缩放。
function dimensions(size?: number, square = false) {
  if (!size) return
  return { width: (square ? size : size * 50 / 34) + 'px', height: size + 'px', flex: 'none', pointerEvents: 'none' as const }
}
const dynamicNames = new Set<string>(dynamics)
const glyphs: Record<string,string>={
  ...symbolGlyphs,...ornaments,toClef:'\uE062',tempo:'\uE1D5',segno:'\uE047',coda:'\uE048',
  '|:':'\uE040',':|':'\uE041',':|:':'\uE042','|':'\uE030','||':'\uE031','|]':'\uE032',
  repeatBar:'\uE500',repeatBars:'\uE501',barRest:'\uE4E3',courtesy:'\uE262',accidental:'\uE261',
}
const paths:Record<string,string>={
  'bracket*': 'M17 6 Q7 17 17 28 M33 6 Q43 17 33 28',
  'circle*': 'M39 17 A14 10 0 1 1 11 17 A14 10 0 1 1 39 17',
  space:'M9 8 V26 M41 8 V26 M13 17H37 M19 11L13 17L19 23 M31 11L37 17L31 23',
  blank:'M18 7 H32 V27 H18Z',blankBar:'M6 5V29 M44 5V29 M11 8 H39 V26 H11Z',
  'cresc*':'M42 10 L7 17 L42 24','dim*':'M8 10 L43 17 L8 24',
  'slur*':'M5 22 Q25 3 45 22',tie:'M5 13 Q25 30 45 13','phrase*':'M3 24 Q25 -2 47 24',
}
const text:Record<string,string>={doubleDot:'••',rhythm:'X',chord:'C⁷',finger:'①',label:'①'}
// Bravura 的原点有的在谱线上，有的在符号底部。按图形的墨迹中心对齐。
const baselines: Record<string, number> = {
  treble:21, bass:12, flat:20, repeatStart:29, repeatEnd:29,
  toClef: 12, tempo: 25, segno: 26, coda: 26,
  fermata: 21, fermataBelow: 13, marcato: 20, accent: 20, staccatissimo: 21,
  trill: 22, upBow: 23, downBow: 21, breath: 20, caesura: 23, pedal: 24, pedalUp: 22,
  leftHand: 25.5, rightHand: 25.5,
}
const y = (name: string) => name.endsWith('Note') && name!=='wholeNote' ? 26 : name.includes('|') ? 29 : baselines[name] ?? 17
function fontSize(name: string) {
  if (name === 'treble' || /^(32|64|128)/.test(name)) return 17
  return name.endsWith('Note') ? 21 : 24
}
</script>

<template>
  <DynamicGlyph v-if="dynamicNames.has(name)" :value="name" :style="dimensions(size)" />
  <TupletIcon v-else-if="name==='tuplet'" :count="3" :style="dimensions(size, true)" />
  <Baseline v-else-if="name==='lyrics'" class="nk-lyrics-icon" :style="dimensions(size, true)" />
  <svg v-else-if="name === 'toKey' || name === 'toTime'" viewBox="0 0 50 34"
    :style="dimensions(size)" font-family="Bravura" font-size="24" text-anchor="middle" aria-hidden="true">
    <template v-if="name === 'toKey'">
      <text x="19" y="13">{{ symbolGlyphs.sharp }}</text>
      <text x="31" y="21">{{ symbolGlyphs.sharp }}</text>
    </template>
    <template v-else>
      <text x="25" y="10.5">{{ timeDigits('3') }}</text>
      <text x="25" y="23.5">{{ timeDigits('4') }}</text>
    </template>
  </svg>
  <svg v-else-if="paths[name] || glyphs[name] || text[name]" viewBox="0 0 50 34"
    :style="dimensions(size)" aria-hidden="true">
    <path v-if="paths[name]" :d="paths[name]" fill="none" stroke="currentColor" stroke-width="1.6"
      :stroke-dasharray="name==='blank'||name==='blankBar' ? '4 2' : undefined"/>
    <text v-else-if="glyphs[name]" x="25" :y="y(name)" font-family="Bravura" :font-size="fontSize(name)"
      text-anchor="middle">{{glyphs[name]}}</text>
    <text v-else x="25" y="23" text-anchor="middle" font-size="17" font-weight="600">{{text[name]}}</text>
  </svg>
</template>

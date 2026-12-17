<script setup lang="ts">
import { ref, useId } from 'vue'
import { useToolHint } from './useToolHint'

defineOptions({ inheritAttrs: false })
const props = defineProps<{
  label: string
  shortcut?: string
  hint?: string
  visibleLabel?: boolean
  disabled?: boolean
}>()
const emit = defineEmits<{ click: [] }>()
const id = useId()
const anchor = '--nk-' + id
const control = ref<HTMLElement>()
const tip = ref<HTMLElement>()
const hints = useToolHint(control, tip, () => props.disabled)
</script>

<template>
  <button ref="control" v-bind="$attrs" :aria-label="label" type="button"
    :aria-disabled="disabled || undefined"
    :aria-describedby="hint || shortcut ? id : undefined" :interestfor="visibleLabel && !hint && !shortcut ? undefined : id"
    :style="{ anchorName: anchor }" @pointerdown="hints.press" @contextmenu="hints.context"
    @click="hints.activate($event) && emit('click')" @touchstart.passive="hints.start"
    @touchmove.passive="hints.move" @touchcancel="hints.cancel" @touchend="hints.release">
    <slot />
  </button>
  <span v-if="!visibleLabel || hint || shortcut" ref="tip" :id="id" popover="hint" role="tooltip" class="nk-tip" :style="{ positionAnchor: anchor }"
    @interest="hints.onInterest" @toggle="hints.toggle">
    {{ hint || label }}<kbd v-if="shortcut">{{ shortcut }}</kbd>
  </span>
</template>

<style scoped>
button {
  --interest-delay-start: .35s;
  --interest-delay-end: .15s;
  interest-delay: var(--interest-delay-start) var(--interest-delay-end);
  touch-action: manipulation;
  user-select: none;
  -webkit-touch-callout: none;
}
button:is(:interest-source, .interest-source) { background: var(--nk-accent-soft); color: var(--nk-accent); }
.nk-tip {
  position: fixed; inset: auto; margin: 0; border: none; border-radius: 7px;
  max-width: calc(100vw - 16px); padding: 7px 11px; box-shadow: 0 3px 12px #11182724;
  background: var(--nk-text); color: var(--nk-surface); font: 500 13px/1.5 system-ui;
}
.nk-tip kbd { margin-left: 10px; font: 12px system-ui; border: 1px solid #ffffff55; border-radius: 4px; padding: 1px 5px; }
@supports (position-area: top) and (position-try-fallbacks: flip-block) {
  .nk-tip { position-area: top; position-try-fallbacks: flip-block; margin: 6px; }
}
@supports not selector(:popover-open) {
  .nk-tip:not(.\:popover-open) { display: none; }
}
@media print { .nk-tip { display: none; } }
</style>

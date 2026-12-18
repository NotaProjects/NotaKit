<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, useId } from 'vue'
import { X } from '@lucide/vue'
import type { Confirmation } from '../composables/confirmation'

defineProps<Confirmation & { danger?: boolean; detail?: string }>()
const emit = defineEmits<{ confirm: []; cancel: [] }>()
const dialog = ref<HTMLDialogElement>()
const description = useId()
onMounted(() => dialog.value?.showModal())
onBeforeUnmount(() => dialog.value?.close())
</script>

<template>
  <dialog ref="dialog" class="modal confirm" :role="danger ? 'alertdialog' : 'dialog'" aria-modal="true"
    :aria-label="title" :aria-describedby="description" @cancel.prevent="emit('cancel')" @keydown.stop>
    <h2>{{ title }}<button aria-label="关闭" @click="emit('cancel')"><X /></button></h2>
    <section class="modal-body">
      <div :id="description">{{ message }}</div>
      <strong v-if="detail">{{ detail }}</strong>
      <footer>
        <button autofocus @click="emit('cancel')">取消</button>
        <button class="primary" :class="{ danger }" @click="emit('confirm')">{{ action }}</button>
      </footer>
    </section>
  </dialog>
</template>

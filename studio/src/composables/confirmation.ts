import { onScopeDispose, shallowRef } from 'vue'

export type Confirmation = { title: string; message: string; action: string }
export type Ask = (question: Confirmation) => Promise<boolean>

export function useConfirmation() {
  const pending = shallowRef<Confirmation>()
  let resolve: ((accepted: boolean) => void) | undefined
  const ask: Ask = question => {
    if (pending.value) return Promise.resolve(false)
    return new Promise<boolean>(done => {
      resolve = done
      pending.value = question
    })
  }
  function answer(accepted: boolean) {
    pending.value = undefined
    resolve?.(accepted)
    resolve = undefined
  }
  onScopeDispose(() => answer(false))
  return { pending, ask, answer }
}

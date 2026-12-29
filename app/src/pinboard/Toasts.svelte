<script module lang="ts">
  export interface Toast {
    id: number
    text: string
    actions: { label: string; run: () => void }[]
  }
</script>

<script lang="ts">
  let { toasts, onDone }: { toasts: Toast[]; onDone: (id: number) => void } = $props()

  // One that asks something stays longer, so there is time to read both answers.
  function leave(toast: Toast): () => () => void {
    return () => {
      const timer = setTimeout(() => onDone(toast.id), toast.actions.length > 0 ? 15000 : 3200)
      return () => clearTimeout(timer)
    }
  }
</script>

<div id="pb-toasts" role="status">
  {#each toasts as toast (toast.id)}
    <div {@attach leave(toast)}>
      {toast.text}
      {#each toast.actions as action (action.label)}
        <button
          onclick={() => {
            onDone(toast.id)
            action.run()
          }}>{action.label}</button
        >
      {/each}
    </div>
  {/each}
</div>

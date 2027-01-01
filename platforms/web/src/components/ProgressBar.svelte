<script lang="ts">
  // How far something is, as a bar (controls.css .progress), which runs to its new value.
  let { value, max = 100, label }: { value: number; max?: number; label?: string } = $props();
  const share = $derived(max > 0 ? Math.min(1, Math.max(0, value / max)) : 0);
</script>

<div class="progress" role="progressbar" aria-label={label} aria-valuemin={0} aria-valuemax={max} aria-valuenow={value}>
  <span style:translate="{(share - 1) * 100}% 0"></span>
</div>

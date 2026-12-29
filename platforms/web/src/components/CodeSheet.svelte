<script lang="ts">
  // Enter Code (docs/ui.md "The Pro sheet"; ADR-0032, ADR-0043): asks for the code
  // (XXXXX-XXXXX-XXXXX-XXXXX; Cancel, Activate, which reads "Checking…" while the owner's list or the
  // Pro server answers), says what entering it sends, and why one is refused, in the apps' words. jf-web
  // decides, by the core's rules. A code that was kept can still need this browser signed in first
  // (ADR-0054): then the offer follows, and only an active code says that Pro is on.
  import { useApp } from '../lib/app';
  import { t } from '../lib/i18n/index.svelte';
  import { codeErrorText, sentText } from '../lib/state/pro.svelte';
  import { toast } from '../lib/state/toast.svelte';
  import Sheet from './Sheet.svelte';

  let { onclose }: { onclose: () => void } = $props();
  const app = useApp();
  let code = $state('');
  let error = $state<string | null>(null);
  let checking = $state(false);
  const sent = $derived(sentText(app.pro.snapshot, t));

  async function activate(event: SubmitEvent) {
    event.preventDefault();
    if (checking) return;
    checking = true;
    error = null;
    const refused = await app.pro.enter(code);
    checking = false;
    if (refused) {
      error = codeErrorText(refused, t, app.pro.snapshot.devices_in_use);
      return;
    }
    if (app.pro.active) toast(t('Jellyfesh Pro is on.'));
    onclose();
    if (!app.pro.active) app.pro.openSignIn();
  }
</script>

<Sheet title={t('Enter Code')} {onclose}>
  <form onsubmit={activate}>
    <label class="field">
      <span>{t('Code')}</span>
      <input
        class="text-field"
        bind:value={code}
        placeholder="XXXXX-XXXXX-XXXXX-XXXXX"
        autocomplete="off"
        autocapitalize="characters"
        spellcheck="false"
        aria-invalid={error !== null}
        aria-describedby={error ? 'code-error' : undefined}
      />
    </label>
    {#if error}<p class="error" id="code-error" role="alert">{error}</p>{/if}
    {#if sent}<p class="sent">{sent}</p>{/if}
    <div class="sheet-actions">
      <button type="button" class="pill quiet" onclick={onclose}>{t('Cancel')}</button>
      <button type="submit" class="pill primary" disabled={code.trim() === '' || checking}>{checking ? t('Checking…') : t('Activate')}</button>
    </div>
  </form>
</Sheet>

<style>
  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-weight: 600;
  }
  input {
    font-family: var(--jf-font-mono, ui-monospace, monospace);
    letter-spacing: 0.02em;
  }
  .error {
    margin: var(--jf-space-s2) 0 0;
    color: var(--jf-danger, var(--jf-ink-90));
  }
  .sent {
    margin: var(--jf-space-s3) 0 0;
    color: var(--jf-ink-70);
    font-size: calc(14px * var(--jf-text-scale, 1));
    line-height: 1.5;
  }
</style>

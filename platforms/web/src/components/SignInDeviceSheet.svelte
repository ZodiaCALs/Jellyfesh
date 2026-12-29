<script lang="ts">
  // Sign In This Device (ADR-0054; docs/sign-in-this-device.md): the owner's list of codes names a Pro
  // server, and this browser is not signed in with it. The sheet says why, what the server keeps, and
  // until when Pro stays on without it; nothing is sent before the person agrees. It opens by itself
  // once (App.svelte), and with Sign In This Device… in Settings › Extensions and in the Pro sheet.
  // Closing it in any way is Not Now, and it goes by itself once this browser is signed in.
  import { tick } from 'svelte';
  import { useApp } from '../lib/app';
  import { language, t } from '../lib/i18n/index.svelte';
  import { codeErrorText, type ProSignIn } from '../lib/state/pro.svelte';
  import Sheet from './Sheet.svelte';

  let { offer, onclose }: { offer: ProSignIn; onclose: () => void } = $props();
  const { pro } = useApp();
  const date = $derived(new Intl.DateTimeFormat(language(), { dateStyle: 'medium' }).format(new Date(offer.until_ms)));
  let button: HTMLButtonElement | undefined = $state();

  async function signIn() {
    await pro.signIn();
    if (pro.snapshot.sign_in?.code_needed) {
      // The code is not with the secrets any more: entering it again signs this browser in.
      onclose();
      pro.openSignIn();
      return;
    }
    // It could not be pressed while it ran, which took the focus from it.
    await tick();
    button?.focus();
  }
</script>

<Sheet title={t('Sign In This Device')} {onclose}>
  <div class="offer">
    <p>{t('Your Jellyfesh Pro code now signs in the devices it is used on, so that the seller can see and limit where it is used.')}</p>
    <p>
      {t(
        'If you sign in, the Jellyfesh Pro server keeps this device’s system and model, the Jellyfesh version, the IP address and the place it suggests, and the times of the first sign-in and the last check, and it counts how often the code is used each day. It never gets the code itself or anything about your music.',
      )}
    </p>
    <p>
      {offer.needed
        ? t('Jellyfesh Pro is paused until you sign in. Your music and everything else go on as before.')
        : t('Jellyfesh Pro stays on until {date} without it, then pauses until you sign in. Your music and everything else go on as before.', { date })}
    </p>
    {#if offer.error && !offer.signing_in}<p class="error" role="alert">{codeErrorText(offer.error, t, offer.devices_in_use)}</p>{/if}
  </div>
  <div class="sheet-actions">
    <button class="pill quiet" onclick={onclose}>{t('Not Now')}</button>
    <button class="pill primary" bind:this={button} disabled={offer.signing_in} onclick={() => void signIn()}
      >{offer.signing_in ? t('Signing In…') : t('Sign In This Device')}</button
    >
  </div>
</Sheet>

<style>
  .offer {
    display: flex;
    flex-direction: column;
    gap: var(--jf-space-s3);
  }
  p {
    margin: 0;
    line-height: 1.5;
    color: var(--jf-ink-90);
  }
  .error {
    color: var(--jf-danger);
  }
</style>

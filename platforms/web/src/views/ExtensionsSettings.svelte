<script lang="ts">
  // Settings › Extensions (docs/ui.md; ADR-0019, ADR-0020, ADR-0021, ADR-0030, ADR-0032): Jellyfesh
  // Pro, then the extensions installed (AI Lyrics, AI Sorting, Customize and others), each as the
  // sources are, with Install from File… in the heading. Jellyfesh Web is sold in no store: Pro
  // comes from an account (ADR-0057: Sign In…, Your Account…, Sign Out…), from a code checked against the owner's
  // list, or signed in with the Pro server when the owner's list or the build names one (ADR-0043, ADR-0054;
  // Sign In This Device… while this browser is not), or from a Pro Preview build. The group says what entering a
  // code sends.
  import ConfirmSheet from '../components/ConfirmSheet.svelte';
  import { useApp } from '../lib/app';
  import { language, t } from '../lib/i18n/index.svelte';
  import { accountEndText, accountProblemText, canSignIn } from '../lib/proAccount';
  import { canCheckAgain, codeText, expiryText, isChecking, sentText, signInText, statusText } from '../lib/state/pro.svelte';
  import SourcesSettings from './SourcesSettings.svelte';

  const app = useApp();
  const pro = app.pro;
  const site = app.jf.website();
  let removing = $state(false);
  let leaving = $state(false);
  const medium = (ms: number) => new Intl.DateTimeFormat(language(), { dateStyle: 'medium' }).format(new Date(ms));
  const status = $derived(statusText(pro.snapshot, t, medium));
  const expiry = $derived(expiryText(pro.snapshot, t, medium));
  const signIn = $derived(signInText(pro.snapshot, t, medium));
  const sent = $derived(sentText(pro.snapshot, t));
  const checkAgain = $derived(canCheckAgain(pro.snapshot));
  const checking = $derived(isChecking(pro.snapshot));
  const account = $derived(pro.snapshot.account);
  const signedIn = $derived(account !== null && account.state !== 'SignedOut');
  const end = $derived(account && accountEndText(account, t, medium));
  const problem = $derived(account && accountProblemText(account, t));
  /** A code kept beside the account, which may be what gives Pro. */
  const beside = $derived(account && codeText(pro.snapshot, t, medium));
  /** Sign In… is the suggested button, unless this browser only has to sign in with its code. */
  const signsIn = $derived(canSignIn(pro.snapshot));
</script>

<section class="group" aria-labelledby="g-pro">
  <h2 id="g-pro" class="section">{t('Jellyfesh Pro')}</h2>
  <div class="card">
    <p class="status" aria-live="polite">{status}</p>
    {#if end}<p class="expiry">{end}</p>{/if}
    {#if problem}<p class="expiry">{problem}</p>{/if}
    {#if signedIn && account?.temporary_password}
      <div class="actions own">
        <p class="expiry">{t('Your password was made for you. Choose your own.')}</p>
        <button class="pill small quiet" onclick={() => (pro.yourAccount = 'password')}>{t('Change Password…')}</button>
      </div>
    {/if}
    {#if beside}<p class="expiry">{beside}</p>{/if}
    {#if signIn}<p class="expiry">{signIn}</p>{/if}
    {#if expiry}<p class="expiry">{expiry}</p>{/if}
    {#if !pro.snapshot.active || checkAgain || pro.snapshot.code || account}
      <div class="actions">
        {#if pro.snapshot.sign_in}
          <button class="pill primary" onclick={() => pro.openSignIn()}>{t('Sign In This Device…')}</button>
        {/if}
        {#if signsIn}
          <button class="pill {pro.snapshot.sign_in ? 'quiet' : 'primary'}" onclick={() => (pro.accountSheet = true)}>{t('Sign In…')}</button>
        {/if}
        {#if signedIn}
          <button class="pill quiet" onclick={() => (pro.yourAccount = 'account')}>{t('Your Account…')}</button>
        {/if}
        {#if !pro.snapshot.active}
          <button class="pill quiet" onclick={() => (pro.codeSheet = true)}>{t('Enter Code…')}</button>
        {/if}
        {#if checkAgain}
          <button class="pill quiet" disabled={checking} onclick={() => void pro.checkAgain()}>{checking ? t('Checking…') : t('Check Again')}</button>
        {/if}
        {#if pro.snapshot.code}
          <button class="pill quiet danger" onclick={() => (removing = true)}>{t('Remove Code…')}</button>
        {/if}
        {#if account}
          <button class="pill quiet" onclick={() => (leaving = true)}>{t('Sign Out…')}</button>
        {/if}
      </div>
    {/if}
    {#if sent}<p class="sent">{sent}</p>{/if}
    {#if site}
      <p class="links">
        <a href="{site}legal/eula.html" target="_blank" rel="noopener">{t('Licence Agreement')}</a>
        <a href="{site}legal/privacy.html" target="_blank" rel="noopener">{t('Privacy Policy')}</a>
        <a href="{site}legal/terms-of-sale.html" target="_blank" rel="noopener">{t('Terms of Sale')}</a>
      </p>
    {/if}
  </div>
</section>

<SourcesSettings extensions />

{#if app.aiLyrics.consents.length > 0}
  <section class="group" aria-labelledby="g-sending">
    <h2 id="g-sending" class="section">{t('Sending Audio')}</h2>
    <ul class="consents">
      {#each app.aiLyrics.consents as consent (consent.plugin + consent.origin)}
        <li>
          <span>{consent.origin}</span>
          <button class="pill quiet" onclick={() => app.aiLyrics.revoke(consent)}>{t('Stop Allowing')}</button>
        </li>
      {/each}
    </ul>
  </section>
{/if}

{#if leaving && account}
  <ConfirmSheet
    title={t('Sign Out of “{name}”?', { name: account.name })}
    message={t('Pro features stop on this device until you sign in again. Your music stays.')}
    action={t('Sign Out')}
    onconfirm={() => {
      void pro.leaveAccount();
      leaving = false;
    }}
    oncancel={() => (leaving = false)}
  />
{/if}

{#if removing}
  <ConfirmSheet
    title={t('Remove the Code?')}
    message={t('Pro features stop until you enter a code or buy Jellyfesh Pro.')}
    action={t('Remove Code')}
    onconfirm={() => {
      void pro.removeCode();
      removing = false;
    }}
    oncancel={() => (removing = false)}
  />
{/if}

<style>
  .group {
    margin-bottom: var(--jf-space-s5);
    padding: var(--jf-space-s5) var(--jf-space-s6) var(--jf-space-s4);
    border-radius: var(--jf-radius-r-2xl);
    background: var(--jf-tint-mist);
    box-shadow:
      inset 0 0 0 1px var(--jf-glass-edge),
      var(--jf-elevation-shadow-1);
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: var(--jf-space-s3);
  }
  .status,
  .expiry,
  .sent,
  .links {
    margin: 0;
  }
  .expiry,
  .sent {
    color: var(--jf-ink-70, var(--jf-ink-90));
    font-size: calc(14px * var(--jf-text-scale, 1));
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--jf-space-s2);
  }
  .own {
    align-items: center;
  }
  .links {
    display: flex;
    flex-wrap: wrap;
    gap: var(--jf-space-s4);
    font-size: calc(14px * var(--jf-text-scale, 1));
  }
  .links a {
    color: var(--jf-accent-text);
  }
  .consents {
    display: flex;
    flex-direction: column;
    gap: var(--jf-space-s2);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .consents li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--jf-space-s3);
    overflow-wrap: anywhere;
  }
</style>

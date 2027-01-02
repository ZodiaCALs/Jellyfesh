<script lang="ts">
  // Sign In to Jellyfesh Pro (ADR-0057; docs/accounts.md; docs/ui.md, "Accounts"), with Make an Account as its second
  // form and, where the account is signed in on as many devices as it allows, its devices, one of which goes for this
  // one. Every rule is jf-web's: the sheet sends what was typed and says what comes back, and what was typed stays until
  // it closes. A password is in its field and in the call that makes a key of it, and nowhere else.
  import { tick, untrack } from 'svelte';
  import { useApp } from '../lib/app';
  import { language, t } from '../lib/i18n/index.svelte';
  import { accountErrorText, accountText } from '../lib/proAccount';
  import type { AccountDevice, AccountError } from '../lib/state/pro.svelte';
  import { toast } from '../lib/state/toast.svelte';
  import AccountDevices from './AccountDevices.svelte';
  import PasswordField from './PasswordField.svelte';
  import Sheet from './Sheet.svelte';
  import Turn from './Turn.svelte';

  let { onclose }: { onclose: () => void } = $props();
  const { pro } = useApp();

  const FORMS = ['signIn', 'make', 'devices'] as const;
  let form = $state<(typeof FORMS)[number]>('signIn');
  // Signed out from elsewhere: the same account again.
  let name = $state(untrack(() => pro.snapshot.account?.name ?? ''));
  let password = $state('');
  let code = $state('');
  /** The devices one of which is to go, and which of them was chosen. */
  let devices = $state.raw<AccountDevice[]>([]);
  let going = $state<string | null>(null);
  let sheet: HTMLFormElement | undefined = $state();

  const task = $derived(pro.snapshot.account_task);
  const busy = $derived(task === 'SigningIn' || task === 'Making');
  const error = $derived(busy ? null : pro.snapshot.account_error);
  /** A code goes along by itself while this browser has one; else the server may ask for it. */
  const hasCode = $derived(pro.snapshot.code !== null);
  const needsCode = $derived(pro.snapshot.sign_up === 'WithCode' && !hasCode);
  const ready = $derived(name.trim() !== '' && password !== '' && !(form === 'make' && needsCode && code.trim() === ''));
  const said = $derived(
    error && accountErrorText(error, t, { devices: pro.snapshot.account_devices?.length ?? devices.length, waitMs: pro.snapshot.account_wait_ms }),
  );

  // Who makes accounts is asked as the sheet opens, and nothing about the person is sent for it. What failed is
  // forgotten as it closes, and what failed after the last one closed as this one opens.
  $effect(() => {
    untrack(() => {
      pro.forgetAccountError();
      void pro.lookForAccounts();
    });
    return () => pro.forgetAccountError();
  });

  /** The field to go on from: the first one that is empty, or the one that was refused. */
  function focus(field?: string) {
    const fields = [...(sheet?.querySelectorAll<HTMLInputElement>('.side:not([inert]) input') ?? [])];
    (fields.find((input) => field && input.id.endsWith(field)) ?? fields.find((input) => input.value === '') ?? fields.at(-1))?.focus();
  }
  $effect(() => {
    void form;
    untrack(() => focus());
  });

  function turn(to: typeof form) {
    pro.forgetAccountError();
    form = to;
  }

  function typed() {
    if (pro.snapshot.account_error) pro.forgetAccountError();
  }

  /** The field that says what was refused, by the end of its id: each form has its own, as one goes while the other
   *  comes. */
  const REFUSED: Partial<Record<AccountError, string>> = {
    Name: 'name',
    Taken: 'name',
    Password: 'password',
    Wrong: 'password',
    CodeNeeded: 'code',
    CodeInvalid: 'code',
    CodeTaken: 'code',
  };

  /** Signs in, or makes the account and signs in to it; `insteadOf` signs that device of the account out first. */
  async function send(insteadOf?: string) {
    if (busy || !ready) return;
    going = insteadOf ?? null;
    const why = form === 'make' ? await pro.makeAccount(name, password, code.trim() || undefined) : await pro.signInAccount(name, password, insteadOf);
    going = null;
    if (why === 'Limit') {
      // An account that was just made is there, and only this browser is not in it yet: what goes on is signing in.
      devices = pro.snapshot.account_devices ?? [];
      form = 'devices';
      return;
    }
    if (why) {
      // (Its button could not be pressed while it ran, which took the focus from it.)
      await tick();
      if (form !== 'devices') focus(REFUSED[why]);
      return;
    }
    const { account, active } = pro.snapshot;
    onclose();
    const medium = (ms: number) => new Intl.DateTimeFormat(language(), { dateStyle: 'medium' }).format(new Date(ms));
    if (active) toast(t('Jellyfesh Pro is on.'));
    else if (account && account.state !== 'SignedOut') toast(accountText(account, t, medium));
  }

  function enterCode() {
    onclose();
    pro.codeSheet = true;
  }
</script>

{#snippet fields(making: boolean)}
  {@const own = making ? 'make' : 'account'}
  <div class="labelled">
    <label for="{own}-name">{t('Account Name')}</label>
    <input
      id="{own}-name"
      name="username"
      class="text-field"
      bind:value={name}
      oninput={typed}
      autocomplete="username"
      autocapitalize="off"
      spellcheck="false"
      aria-invalid={error === 'Name' || error === 'Taken' || undefined}
      aria-describedby={[making && 'make-name-help', said && 'account-error'].filter(Boolean).join(' ') || undefined}
    />
    {#if making}<p class="help" id="make-name-help">{t('3 to 64 letters, numbers and . _ - @ +, without spaces.')}</p>{/if}
  </div>
  <PasswordField
    id="{own}-password"
    label={t('Password')}
    bind:value={password}
    oninput={typed}
    autocomplete={making ? 'new-password' : 'current-password'}
    help={making ? t('At least 8 characters.') : null}
    wrong={error === 'Password' || error === 'Wrong'}
    describedby={said ? 'account-error' : undefined}
  />
{/snippet}

<Sheet title={form === 'make' ? t('Make an Account') : t('Sign In to Jellyfesh Pro')} {onclose}>
  <form
    bind:this={sheet}
    onsubmit={(event) => {
      event.preventDefault();
      if (form !== 'devices') void send();
    }}
  >
    <Turn at={form} order={FORMS.indexOf(form)}>
      {#snippet children(form)}
        <div class="fields">
          {#if form === 'signIn'}
            <p>{t('Sign in with the account you were given, or make one of your own.')}</p>
            {@render fields(false)}
          {:else if form === 'make'}
            {@render fields(true)}
            {#if hasCode}
              <p>{t('Your Jellyfesh Pro code belongs to the account from then on. Its devices go on as before.')}</p>
            {:else}
              <div class="labelled">
                <label for="make-code">{needsCode ? t('Code') : t('Code (Optional)')}</label>
                <input
                  id="make-code"
                  name="code"
                  class="text-field code"
                  bind:value={code}
                  oninput={typed}
                  placeholder="XXXXX-XXXXX-XXXXX-XXXXX"
                  autocomplete="off"
                  autocapitalize="characters"
                  spellcheck="false"
                  aria-invalid={error?.startsWith('Code') || undefined}
                  aria-describedby={['make-code-help', said && 'account-error'].filter(Boolean).join(' ')}
                />
                <p class="help" id="make-code-help">
                  {needsCode
                    ? t('Your Jellyfesh Pro code belongs to the account from then on. Its devices go on as before.')
                    : t('Without a code, Pro turns on when the seller gives it to your account.')}
                </p>
              </div>
            {/if}
          {:else}
            <p>{accountErrorText('Limit', t, { devices: devices.length })}</p>
            <AccountDevices {devices} label={t('Devices')}>
              {#snippet action(device)}
                <button type="button" class="pill small quiet" disabled={busy} onclick={() => void send(device.id)}
                  >{going === device.id ? t('Signing In…') : t('Sign Out and Sign In Here')}</button
                >
              {/snippet}
            </AccountDevices>
          {/if}
        </div>
      {/snippet}
    </Turn>
    <p class="sent">
      {t(
        'Signing in tells the Jellyfesh Pro server this device’s system and model and the Jellyfesh version. The server sees the IP address and the place it suggests, and keeps them with the times of the first sign-in and the last check. Your password stays on this device: only a key made from it is sent. Nothing about your music is sent.',
      )}
    </p>
    {#if said && !(form === 'devices' && error === 'Limit')}<p class="error" id="account-error" role="alert">{said}</p>{/if}
    <div class="sheet-actions">
      {#if form !== 'signIn'}
        <button type="button" class="pill quiet back" disabled={busy} onclick={() => turn('signIn')}>{t('Back')}</button>
      {/if}
      <button type="button" class="pill quiet" onclick={onclose}>{t('Cancel')}</button>
      {#if form === 'signIn'}
        <button type="submit" class="pill primary" disabled={busy || !ready}>{busy ? t('Signing In…') : t('Sign In')}</button>
      {:else if form === 'make'}
        <button type="submit" class="pill primary" disabled={busy || !ready}>{busy ? t('Making the Account…') : t('Make an Account')}</button>
      {/if}
    </div>
    {#if form === 'signIn'}
      <div class="others">
        {#if pro.snapshot.sign_up !== 'Closed'}
          <button type="button" class="pill small quiet" disabled={busy} onclick={() => turn('make')}>{t('Make an Account…')}</button>
        {/if}
        <button type="button" class="pill small quiet" disabled={busy} onclick={enterCode}>{t('Enter Code Instead…')}</button>
      </div>
    {/if}
  </form>
</Sheet>

<style>
  .fields {
    display: flex;
    flex-direction: column;
    gap: var(--jf-space-s4);
  }
  p {
    margin: 0;
    line-height: 1.5;
  }
  .code {
    font-family: var(--jf-font-mono, ui-monospace, monospace);
    letter-spacing: 0.02em;
  }
  .sent {
    margin-top: var(--jf-space-s4);
    color: var(--jf-ink-70);
    font-size: calc(13px * var(--jf-text-scale, 1));
  }
  .error {
    margin-top: var(--jf-space-s4);
    color: var(--jf-danger);
  }
  .back {
    margin-inline-end: auto;
  }
  .others {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--jf-space-s2);
    margin-top: var(--jf-space-s3);
  }
</style>

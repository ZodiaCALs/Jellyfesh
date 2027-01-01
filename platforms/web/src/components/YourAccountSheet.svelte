<script lang="ts">
  // Your Account (ADR-0057; docs/accounts.md; docs/ui.md, "Accounts"): who is signed in and how its Pro stands, the
  // devices it is signed in on, another password, a code while it has no Pro, and the account's end, which asks with the
  // password. It opens from Settings › Extensions › Jellyfesh Pro.
  import { tick, untrack } from 'svelte';
  import { useApp } from '../lib/app';
  import { language, t } from '../lib/i18n/index.svelte';
  import { accountEndText, accountErrorText, accountText, devicesText } from '../lib/proAccount';
  import type { AccountError, ProAccount } from '../lib/state/pro.svelte';
  import AccountDevices from './AccountDevices.svelte';
  import PasswordField from './PasswordField.svelte';
  import Sheet from './Sheet.svelte';

  let { account, password: begins = false, onclose }: { account: ProAccount; /** Change Password… opened it. */ password?: boolean; onclose: () => void } = $props();
  const { pro } = useApp();
  const medium = (ms: number) => new Intl.DateTimeFormat(language(), { dateStyle: 'medium' }).format(new Date(ms));
  const end = $derived(accountEndText(account, t, medium));
  const task = $derived(pro.snapshot.account_task);
  const devices = $derived(pro.snapshot.account_devices);

  let changing = $state(untrack(() => begins));
  let current = $state('');
  let next = $state('');
  let changed = $state(false);
  let deleting = $state(false);
  let last = $state('');
  /** What failed, and in which part of the sheet it says so. */
  let failed = $state<{ of: 'devices' | 'password' | 'deleting'; why: AccountError } | null>(null);
  let form: HTMLFormElement | undefined = $state();
  let change: HTMLButtonElement | undefined = $state();

  $effect(() => {
    void untrack(() => run('devices', pro.loadAccountDevices()));
    return () => pro.forgetAccountError();
  });
  $effect(() => {
    if (changing) form?.querySelector<HTMLInputElement>('#current-password')?.focus();
  });

  /** Waits for something, and says where it failed. */
  async function run(of: NonNullable<typeof failed>['of'], act: Promise<AccountError | null>): Promise<boolean> {
    if (failed?.of === of) failed = null;
    const why = await act;
    if (why) failed = { of, why };
    return !why;
  }
  const why = (of: NonNullable<typeof failed>['of']) =>
    failed?.of === of ? accountErrorText(failed.why, t, { waitMs: pro.snapshot.account_wait_ms }) : null;

  async function changePassword(event: SubmitEvent) {
    event.preventDefault();
    if (current === '' || next === '' || task === 'ChangingPassword') return;
    if (await run('password', pro.changeAccountPassword(current, next))) {
      close();
      changed = true;
    } else {
      await tick();
      form?.querySelector<HTMLInputElement>(`#${failed?.why === 'Password' ? 'new' : 'current'}-password`)?.focus();
    }
  }
  function close() {
    [current, next, changing] = ['', '', false];
    if (failed?.of === 'password') failed = null;
    void tick().then(() => change?.focus());
  }

  async function deleteAccount(event: SubmitEvent) {
    event.preventDefault();
    if (last === '' || task === 'Deleting') return;
    if (!(await run('deleting', pro.deleteAccount(last)))) return;
    deleting = false;
    onclose();
  }
</script>

{#snippet problem(of: 'devices' | 'password' | 'deleting')}{@const text = why(of)}{#if text}<p class="error" id="{of}-error" role="alert">{text}</p>{/if}{/snippet}

<Sheet title={t('Your Account')} {onclose}>
  <div class="account">
    <div class="who">
      <p class="name">{account.name}</p>
      <p>{accountText(account, t, medium)}</p>
      {#if end}<p class="note">{end}</p>{/if}
    </div>

    <section aria-labelledby="account-devices">
      <div class="heading">
        <h3 id="account-devices">{devicesText(account, devices?.length ?? null, t)}</h3>
        {#if devices && devices.some((device) => !device.this_device)}
          <button class="pill small quiet" disabled={task === 'SigningOut'} onclick={() => void run('devices', pro.signOutAccountDevices())}>{t('Sign Out All Others')}</button>
        {/if}
      </div>
      {#if devices}
        <AccountDevices {devices} label={t('Devices')}>
          {#snippet action(device)}
            {#if !device.this_device}
              <button class="pill small quiet" disabled={task === 'SigningOut'} onclick={() => void run('devices', pro.signOutAccountDevices(device.id))}>{t('Sign Out')}</button>
            {/if}
          {/snippet}
        </AccountDevices>
      {:else if task === 'LoadingDevices'}
        <p class="note">{t('Loading…')}</p>
      {/if}
      {@render problem('devices')}
    </section>

    <section aria-labelledby="account-password-title">
      <h3 id="account-password-title">{t('Password')}</h3>
      {#if changing}
        <form bind:this={form} onsubmit={changePassword}>
          <!-- For the browser's password manager: whose password it is. -->
          <input class="sr-only" type="text" name="username" autocomplete="username" value={account.name} readonly tabindex="-1" aria-hidden="true" />
          <PasswordField
            id="current-password"
            label={t('Current Password')}
            bind:value={current}
            autocomplete="current-password"
            wrong={failed?.of === 'password' && failed.why === 'Wrong'}
            describedby={failed?.of === 'password' ? 'password-error' : undefined}
          />
          <PasswordField
            id="new-password"
            label={t('New Password')}
            bind:value={next}
            autocomplete="new-password"
            help={t('At least 8 characters.')}
            wrong={failed?.of === 'password' && failed.why === 'Password'}
          />
          {@render problem('password')}
          <div class="buttons">
            <button type="submit" class="pill small quiet" disabled={current === '' || next === '' || task === 'ChangingPassword'}>{t('Change Password')}</button>
            <button type="button" class="pill small quiet" onclick={close}>{t('Cancel')}</button>
          </div>
        </form>
      {:else}
        {#if account.temporary_password}<p>{t('Your password was made for you. Choose your own.')}</p>{/if}
        <div class="buttons">
          <button
            class="pill small quiet"
            bind:this={change}
            onclick={() => {
              changed = false;
              changing = true;
            }}>{t('Change Password…')}</button
          >
          <span class="note" aria-live="polite">{changed ? t('Your password is changed.') : ''}</span>
        </div>
      {/if}
    </section>

    <div class="sheet-actions">
      <button class="pill quiet danger" onclick={() => (deleting = true)}>{t('Delete Account…')}</button>
      {#if account.state !== 'On' && account.state !== 'Unchecked'}
        <button
          class="pill quiet"
          onclick={() => {
            onclose();
            pro.codeSheet = true;
          }}>{t('Add a Code…')}</button
        >
      {/if}
      <button class="pill primary" onclick={onclose}>{t('Done')}</button>
    </div>
  </div>
</Sheet>

{#if deleting}
  <Sheet
    title={t('Delete the Account “{name}”?', { name: account.name })}
    onclose={() => {
      deleting = false;
      last = '';
      if (failed?.of === 'deleting') failed = null;
    }}
  >
    <form onsubmit={deleteAccount}>
      <p>{t('Its name, devices and history are deleted from the Jellyfesh Pro server, and its Pro ends. This can’t be undone.')}</p>
      <PasswordField
        id="last-password"
        label={t('Password')}
        bind:value={last}
        autocomplete="current-password"
        wrong={failed?.of === 'deleting' && failed.why === 'Wrong'}
        describedby={failed?.of === 'deleting' ? 'deleting-error' : undefined}
      />
      {@render problem('deleting')}
      <div class="sheet-actions">
        <button type="button" class="pill quiet" onclick={() => (deleting = false)}>{t('Cancel')}</button>
        <button type="submit" class="pill quiet danger" disabled={last === '' || task === 'Deleting'}>{t('Delete Account')}</button>
      </div>
    </form>
  </Sheet>
{/if}

<style>
  .account,
  form {
    display: flex;
    flex-direction: column;
  }
  .account {
    gap: var(--jf-space-s5);
  }
  form {
    gap: var(--jf-space-s4);
  }
  section {
    display: flex;
    flex-direction: column;
    gap: var(--jf-space-s3);
  }
  .who {
    display: flex;
    flex-direction: column;
    gap: var(--jf-space-s1);
  }
  p {
    margin: 0;
    line-height: 1.5;
  }
  .name {
    font-size: calc(20px * var(--jf-text-scale, 1));
    font-weight: 700;
    line-height: 1.3;
    overflow-wrap: anywhere;
  }
  h3 {
    margin: 0;
    font-size: calc(15px * var(--jf-text-scale, 1));
    font-weight: 700;
  }
  .heading {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--jf-space-s2);
  }
  .buttons {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--jf-space-s2);
  }
  .note {
    color: var(--jf-ink-70);
    font-size: calc(13px * var(--jf-text-scale, 1));
  }
  .error {
    color: var(--jf-danger);
  }
  .account > .sheet-actions {
    margin-top: 0;
  }
</style>

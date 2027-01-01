<script lang="ts">
  // The shell, the reference layout of every app (ADR-0023): navigation (from 761 px the floating
  // sidebar panel, or the top bar or the icon rail in its place, ADR-0050; the phone tabs Home,
  // Library, Search, Sources and Settings below it, the Library tab switching Albums, Artists, Songs,
  // Playlists and Favourites), the current page, the player floating over every page, Settings
  // included (the capsule under 900 px, the player bar from 900 px on; only the one shown exists, so
  // only its clock runs), Now Playing over everything, the sheets the library's menus open, files
  // dropped anywhere, and the shared keyboard shortcuts. Luminous (v0.0.6) with Misty 1.2's grades
  // (v0.0.10): the panel and the top bar are floating Mist glass, the player and the phone tabs are
  // Veil capsules floating over the content, which fades out just above them.
  import { MediaQuery } from 'svelte/reactivity';
  import AccountSheet from './components/AccountSheet.svelte';
  import ConfirmSheet from './components/ConfirmSheet.svelte';
  import DownloadSheet from './components/DownloadSheet.svelte';
  import GatheringNotice from './components/GatheringNotice.svelte';
  import ForYouView from './views/ForYou.svelte';
  import CsvImportSheet from './components/CsvImportSheet.svelte';
  import { csvImports } from './lib/csv.svelte';
  import ConsentSheet from './components/ConsentSheet.svelte';
  import GetInfoSheet from './components/GetInfoSheet.svelte';
  import CodeSheet from './components/CodeSheet.svelte';
  import NameSheet from './components/NameSheet.svelte';
  import PlaylistPicker from './components/PlaylistPicker.svelte';
  import PluginGuide from './components/PluginGuide.svelte';
  import ProSheet from './components/ProSheet.svelte';
  import SignInDeviceSheet from './components/SignInDeviceSheet.svelte';
  import SortSheet from './components/SortSheet.svelte';
  import WelcomeSheet from './components/WelcomeSheet.svelte';
  import YourAccountSheet from './components/YourAccountSheet.svelte';
  import Icon from './components/Icon.svelte';
  import Capsule from './components/Capsule.svelte';
  import PlayerBar from './components/PlayerBar.svelte';
  import Sidebar from './components/Sidebar.svelte';
  import TopBar from './components/TopBar.svelte';
  import { anew } from './lib/anew.svelte';
  import { type App as AppState, provideApp } from './lib/app';
  import { t } from './lib/i18n/index.svelte';
  import { repeats, runCommand } from './lib/commands';
  import type { ShortcutCommand } from './lib/core/types';
  import { followLayout, MAC, pressedKey } from './lib/keys';
  import { bottomPlayer } from './lib/look';
  import { come, comes, facing, glidesTo, leaving, notePress, type Place, placeOf, plan, pop, setAside } from './lib/motion';
  import { hasSearch, libraryPlaces, phoneTabs, placeGroups, placesAt, SETTINGS } from './lib/places';
  import { placeLists } from './lib/near.svelte';
  import { LIBRARY_PLACES, type Tab } from './lib/state/nav.svelte';
  import { opening } from './lib/state/opening.svelte';
  import { openSheets } from './lib/state/openSheets.svelte';
  import { pluginGuide } from './lib/state/pluginGuide.svelte';
  import { sheets } from './lib/state/sheets.svelte';
  import { toast, toasts } from './lib/state/toast.svelte';
  import { welcome } from './lib/state/welcome.svelte';
  import { chosenInView, glides } from './lib/tracks';
  import NowPlaying from './nowplaying/NowPlaying.svelte';
  import Albums from './views/Albums.svelte';
  import Artists from './views/Artists.svelte';
  import Browse from './views/Browse.svelte';
  import Favourites from './views/Favourites.svelte';
  import Home from './views/Home.svelte';
  import PlaylistPage from './views/PlaylistPage.svelte';
  import Playlists from './views/Playlists.svelte';
  import SearchView from './views/SearchView.svelte';
  import Songs from './views/Songs.svelte';
  import SourcePage from './views/SourcePage.svelte';
  import SourceRoot from './views/SourceRoot.svelte';
  import SourcesView from './views/SourcesView.svelte';

  let { app }: { app: AppState } = $props();
  // The app object is made once, before mounting, and never replaced.
  // svelte-ignore state_referenced_locally
  provideApp(app);
  // svelte-ignore state_referenced_locally
  const { nav, player, files } = app;
  // The welcome guide, once, when the page first opens (ADR-0042), the plugin guide after it, also once
  // (ADR-0048), then the offer to sign this device in, once when there is one (ADR-0054): each as soon as
  // nothing else is open, Now Playing and the opening animation's cover included.
  // svelte-ignore state_referenced_locally
  welcome.start(app.settings, location.search);
  // svelte-ignore state_referenced_locally
  pluginGuide.start(app.settings, location.search);
  const alone = $derived(openSheets.count === 0 && !welcome.open && !pluginGuide.open && !nav.nowPlaying && !opening.playing);
  $effect(() => {
    if (!alone) return;
    if (welcome.due) welcome.show();
    else if (pluginGuide.due) pluginGuide.show();
    else if (app.pro.snapshot.sign_in?.prompt) app.pro.openSignIn();
  });

  const wide = new MediaQuery('min-width: 900px');
  /** Where the places are: a window from 761 px has them as Settings › Appearance › Layout says. */
  const beside = new MediaQuery('min-width: 761px');
  const places = $derived(placesAt(beside.current, app.settings.value.navigation));
  /** The top bar's search field stands for Search: its page has none of its own then. */
  const searchInBar = $derived(places === 'top_bar' && hasSearch(app.look.value));
  let topBar: ReturnType<typeof TopBar> | undefined = $state();
  let fileInput: HTMLInputElement | undefined = $state();
  let content: HTMLElement | undefined = $state();

  // The page that shows, and Now Playing: each comes anew every time.
  const visit = anew(() => nav.route);
  const stage = anew(() => nav.nowPlaying);

  // Each page keeps where it was scrolled to: a page opened anew starts at its top, and going
  // back finds the one below where it was left (the content column is the one scroller).
  const offsets = new WeakMap<object, number>();
  let shown: object | null = null;
  /** Where the page that goes was scrolled to, and where it lay in the column. */
  let leftAt = 0;
  let lay: Place | undefined;
  $effect.pre(() => {
    const route = nav.route;
    if (shown && content) {
      leftAt = content.scrollTop;
      offsets.set(shown, leftAt);
      const page = content.querySelector<HTMLElement>(':scope > .route:not([inert])');
      lay = page ? placeOf(page) : undefined;
    }
    shown = route;
  });

  // Which way a page comes from (docs/ui.md, "Movement"): the places in the order they are listed in, and the
  // library's as the sections of the phones' Library tab.
  $effect.pre(() => {
    nav.order = [...placeGroups(app.look.value).flat(), SETTINGS].map((place) => place.id);
    nav.tabbed = !beside.current;
  });
  $effect(() => {
    nav.opened();
    there = false;
  });

  /** A page on its way out: it stays where it was drawn, whatever the next one's place is. */
  function goes(page: HTMLElement) {
    const transition = leaving(page, plan().gone);
    if (transition.duration) setAside(page, content ?? null, lay);
    return transition;
  }
  /** The player is there already: as the app opens, and as Now Playing goes from over it. */
  let there = true;
  $effect.pre(() => {
    if (nav.nowPlaying) there = true;
  });
  /** How far the player is from the window's lower edge, where it comes from and goes to. */
  const under = (element: Element) => innerHeight - element.getBoundingClientRect().top;
  /** The player comes as the first song starts... */
  function arrives(element: Element) {
    const { comes: how, edge } = plan().player;
    if (!there && how) come(element, edge ? { ...how, y: under(element) } : how);
    there = false;
  }
  /** ...and goes as the queue ends, or under Now Playing. */
  function departs(element: Element) {
    const { goes: how, edge } = plan().player;
    if (nav.nowPlaying) return leaving(element, plan().gone);
    return leaving(element, how && edge ? { ...how, y: under(element) } : how);
  }

  /** A tick that a press gives grows in. */
  function ticked(event: Event) {
    const box = event.target;
    if (box instanceof HTMLInputElement && box.matches('.checkbox') && box.checked) pop(box, true, '::before');
  }

  // The aurora drifts while music plays (app.css).
  $effect(() => {
    document.documentElement.toggleAttribute('data-playing', player.playing);
  });
  $effect(() => {
    const route = nav.route;
    const element = content;
    if (!element) return;
    const top = offsets.get(route) ?? 0;
    element.scrollTop = top;
    if (top > 0) placeLists();
    for (const page of element.querySelectorAll<HTMLElement>(':scope > .route[inert]')) {
      page.style.marginTop = `${element.scrollTop - leftAt}px`;
    }
    // A page that loads its rows after the first paint is not tall enough yet: try once more.
    if (top > 0) requestAnimationFrame(() => (element.scrollTop = top));
  });
  let dragging = $state(false);
  let dragDepth = 0;
  let installEvent = $state<(Event & { prompt(): Promise<void> }) | null>(null);

  const bottom = $derived(bottomPlayer(app.look.value.mini_player, wide.current));
  /** The library place the phones' Library tab opens: the one last shown. */
  let lastLibrary = $state<Tab>('albums');
  $effect(() => {
    if (LIBRARY_PLACES.includes(nav.place)) lastLibrary = nav.place;
  });
  function onTab(id: Tab): boolean {
    return id === 'albums' ? LIBRARY_PLACES.includes(nav.place) : nav.place === id;
  }
  function goTab(id: Tab) {
    nav.switchTab(id === 'albums' && LIBRARY_PLACES.includes(lastLibrary) ? lastLibrary : id);
  }

  async function play(list: File[]) {
    if (list.length === 0) return;
    const entries = await files.add(list);
    if (entries.length === 0) {
      toast(t('Nothing to play in what was dropped.'));
      return;
    }
    player.playEntries(entries, 0);
  }

  function hasFiles(event: DragEvent): boolean {
    return [...(event.dataTransfer?.types ?? [])].includes('Files');
  }

  function typing(target: EventTarget | null): boolean {
    const element = target as HTMLElement | null;
    if (!element) return false;
    return element.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(element.tagName);
  }

  /** The Search key, once Now Playing has gone (what it covers cannot take the focus): the top bar's
   *  field, or Search's page, whose own field takes the focus. */
  let searching = $state(false);
  $effect(() => {
    if (!searching) return;
    if (nav.nowPlaying) {
      nav.closeNowPlaying();
      return;
    }
    searching = false;
    if (searchInBar) void topBar?.focusSearch();
    else if (nav.route.view === 'search') content?.querySelector<HTMLInputElement>('.search-field input')?.focus();
    else nav.switchTab('search');
  });

  /** A menu or other popover that is open: Esc closes it and nothing else. */
  function popoverOpen(): boolean {
    try {
      return document.querySelector(':popover-open') !== null;
    } catch {
      return false;
    }
  }

  // The shortcut keys (docs/shortcut-keys.md, ADR-0052): the look has them, the core says which command a
  // press is for, and the page carries it out.
  followLayout();
  const shortcuts = $derived(JSON.stringify(app.look.value.shortcuts));

  /** Whether the control with the focus takes this key: Space presses it, an arrow with Shift moves a
   *  slider, a character is for a list that searches as one types. Keys with Ctrl, Alt or ⌘ are the page's. */
  function controlTakes(event: KeyboardEvent): boolean {
    if (event.ctrlKey || event.metaKey || event.altKey) return false;
    const element = event.target as HTMLElement;
    if (event.key === ' ') return element.closest('button, a, [role="slider"], [role="switch"], summary') !== null;
    if (event.shiftKey && event.key.startsWith('Arrow')) return element.closest('[role="slider"], input') !== null;
    // Esc: a menu took it (and closed), or an open one is about to close with it.
    if (event.key === 'Escape') return event.defaultPrevented || popoverOpen();
    return event.defaultPrevented;
  }

  function key(event: KeyboardEvent) {
    if (event.isComposing || controlTakes(event)) return;
    const press = pressedKey(app.jf, event, MAC);
    const command = app.jf.shortcut_for(shortcuts, press, typing(event.target)) as ShortcutCommand | undefined;
    if (!command) return;
    // Held down, most commands act once; the page takes the key all the same.
    const done =
      (event.repeat && !repeats(command)) ||
      runCommand(app, command, { search: () => (searching = true), covered: document.querySelector('dialog[open]') !== null });
    if (done) event.preventDefault();
  }
</script>

<svelte:window
  onkeydown={key}
  onclickcapture={notePress}
  onchange={ticked}
  onbeforeinstallprompt={(event) => {
    event.preventDefault();
    installEvent = event as unknown as Event & { prompt(): Promise<void> };
  }}
  ondragenter={(event) => {
    if (!hasFiles(event)) return;
    dragDepth += 1;
    dragging = true;
  }}
  ondragleave={() => {
    dragDepth = Math.max(0, dragDepth - 1);
    if (dragDepth === 0) dragging = false;
  }}
  ondragover={(event) => {
    if (!hasFiles(event)) return;
    event.preventDefault();
    if (event.dataTransfer) event.dataTransfer.dropEffect = 'copy';
  }}
  ondrop={(event) => {
    if (!hasFiles(event)) return;
    event.preventDefault();
    dragDepth = 0;
    dragging = false;
    void play([...(event.dataTransfer?.files ?? [])]);
  }}
/>

<a class="skip" href="#main">{t('Skip to content')}</a>

<div
  class="shell"
  class:with-player={player.current !== null}
  class:with-rail={places === 'rail'}
  class:with-bar={places === 'top_bar'}
  inert={nav.nowPlaying}
>
  {#if places === 'top_bar'}
    <TopBar bind:this={topBar} onopenfiles={() => fileInput?.click()} />
  {:else}
    <Sidebar rail={places === 'rail'} onopenfiles={() => fileInput?.click()} />
  {/if}

  <main class="content" id="main" tabindex="-1" bind:this={content}>
    {#if nav.stack.length > 1}
      <button class="back-button" onclick={() => nav.back()}><Icon name="back" size={18} />{t('Back')}</button>
    {/if}
    {#if !beside.current && LIBRARY_PLACES.includes(nav.route.view as Tab)}
      <nav class="pill-tabs library-tabs" aria-label={t('Library')} use:chosenInView={nav.route.view} use:glides={nav.route.view}>
        {#each libraryPlaces(app.look.value) as { id, label } (id)}
          <button class:on={nav.route.view === id} aria-current={nav.route.view === id ? 'page' : undefined} onclick={() => nav.switchTab(id)}
            >{t(label)}</button
          >
        {/each}
      </nav>
    {/if}
    {#key visit.shown}
      {@const route = nav.route}
      <div class="route" out:goes>
        {#if route.view === 'browse'}
          <Browse plugin={route.plugin} item={route.item} songsListed={route.songsListed ?? true} />
        {:else if route.view === 'source'}
          <SourcePage plugin={route.plugin} />
        {:else if route.view === 'root'}
          <SourceRoot plugin={route.plugin} />
        {:else if route.view === 'playlist'}
          <PlaylistPage id={route.id} />
        {:else if route.view === 'albums'}
          <Albums />
        {:else if route.view === 'artists'}
          <Artists />
        {:else if route.view === 'songs'}
          <Songs />
        {:else if route.view === 'playlists'}
          <Playlists />
        {:else if route.view === 'favourites'}
          <Favourites />
        {:else if route.view === 'foryou'}
          <ForYouView />
        {:else if route.view === 'search'}
          <SearchView field={!searchInBar} />
        {:else if route.view === 'sources'}
          <SourcesView />
        {:else if route.view === 'settings'}
          <!-- Settings and its sections load when Settings first opens, not with the first screen
               (scripts/postbuild.mjs keeps them in the app shell for offline use). -->
          {#await import('./views/Settings.svelte') then { default: Settings }}
            <Settings
              installPrompt={installEvent !== null}
              oninstall={async () => {
                await installEvent?.prompt();
                installEvent = null;
              }}
            />
          {/await}
        {:else}
          <Home onopenfiles={() => fileInput?.click()} />
        {/if}
      </div>
    {/key}
  </main>

  <div class="dock">
    {#if player.problem && !nav.nowPlaying}
      <p class="banner" role="alert" use:comes={facing(plan().notice.comes, -1)} out:leaving={facing(plan().notice.goes, -1)}>
        <Icon name="alert" size={18} /><span>{player.problem}</span>
        <button class="icon-button in-row" aria-label={t('Close')} onclick={() => (player.problem = null)}><Icon name="close" /></button>
      </p>
    {/if}
    <!-- Covered by Now Playing: not drawn at all, so its clock does not run. It goes as that comes. -->
    {#if player.current && !nav.nowPlaying}
      <div class="player" use:arrives out:departs>
        {#if bottom === 'bar'}<PlayerBar />{:else}<Capsule floating={bottom === 'floating'} />{/if}
      </div>
    {/if}
  </div>

  <nav class="tabs glass-veil marks" aria-label={t('Library sections')} use:glides={nav.place}>
    {#each phoneTabs(app.look.value) as { id, label, icon } (id)}
      <button aria-current={onTab(id) ? 'page' : undefined} onclick={() => goTab(id)}>
        <span class="tab-pill" class:marked={onTab(id)}><Icon name={icon} /></span><span>{t(label)}</span>
      </button>
    {/each}
  </nav>
</div>

{#if welcome.open}
  <WelcomeSheet onclose={() => welcome.close(app.settings)} />
{/if}

{#if pluginGuide.open}
  <PluginGuide onclose={() => pluginGuide.close(app.settings)} />
{/if}

{#if app.pro.sheet}
  <ProSheet onclose={() => (app.pro.sheet = false)} />
{/if}
{#if app.pro.signInSheet && app.pro.snapshot.sign_in}
  <SignInDeviceSheet offer={app.pro.snapshot.sign_in} onclose={() => app.pro.closeSignIn()} />
{/if}

{#if app.pro.accountSheet}
  <AccountSheet onclose={() => (app.pro.accountSheet = false)} />
{/if}
{#if app.pro.yourAccount && app.pro.snapshot.account}
  <YourAccountSheet account={app.pro.snapshot.account} password={app.pro.yourAccount === 'password'} onclose={() => (app.pro.yourAccount = null)} />
{/if}

{#if app.pro.codeSheet}
  <CodeSheet onclose={() => (app.pro.codeSheet = false)} />
{/if}

{#if app.aiSorting.sheet}
  {#key app.aiSorting.sheet}
    <SortSheet target={app.aiSorting.sheet} />
  {/key}
{/if}

{#if app.aiLyrics.asking}
  {@const asking = app.aiLyrics.asking}
  <ConsentSheet row={asking.row} origin={asking.origin} />
{/if}

{#if app.aiLyrics.deleting}
  {@const deleting = app.aiLyrics.deleting}
  <ConfirmSheet
    title={t('Delete These Lyrics?')}
    message={t('You can make them again.')}
    action={t('Delete')}
    onconfirm={() => {
      const row = deleting;
      app.aiLyrics.deleting = null;
      app.aiLyrics.deleteMade(row);
    }}
    oncancel={() => (app.aiLyrics.deleting = null)}
  />
{/if}

{#if sheets.downloading}
  {#key sheets.downloading}
    <DownloadSheet asking={sheets.downloading} onclose={() => (sheets.downloading = null)} />
  {/key}
{/if}
{#if sheets.naming}
  {@const naming = sheets.naming}
  <NameSheet {naming} onclose={() => (sheets.naming = null)} />
{/if}
{#if sheets.picking}
  {@const picking = sheets.picking}
  <PlaylistPicker {picking} onclose={() => (sheets.picking = null)} />
{/if}
{#if csvImports.view}
  <CsvImportSheet view={csvImports.view} />
{/if}
{#if sheets.asking}
  {@const asking = sheets.asking}
  <ConfirmSheet
    title={asking.title}
    message={asking.message}
    action={asking.action}
    destructive={false}
    other={asking.other ? { label: asking.other, run: () => asking.answer('other') } : null}
    onconfirm={() => asking.answer(true)}
    oncancel={() => asking.answer(false)}
  />
{/if}
{#if sheets.deleting}
  {@const deleting = sheets.deleting}
  <ConfirmSheet
    title={t('Delete “{name}”?', { name: deleting.name })}
    message={t('The songs stay in your library.')}
    action={t('Delete Playlist')}
    onconfirm={() => {
      // Read before the sheet closes: once `sheets.deleting` is null, so is this block's `deleting`.
      const target = deleting;
      sheets.deleting = null;
      app.collections.deletePlaylist(target.id);
      target.then?.();
    }}
    oncancel={() => (sheets.deleting = null)}
  />
{/if}

{#if nav.info}
  {@const info = nav.info}
  <GetInfoSheet plugin={info.plugin} item={info.item} onclose={() => (nav.info = null)} />
{/if}

{#each stage.shown.is ? [stage.shown] : [] as open (open)}
  <NowPlaying />
{/each}

<!-- Where the player's artwork flies into Now Playing and back (src/lib/flight.ts). -->
<div class="sky" data-role="sky" aria-hidden="true"></div>

{#if dragging}
  <div class="drop" aria-hidden="true" use:comes={plan().loaded} out:leaving={plan().gone}>
    <div class="drop-card"><Icon name="file" size={32} />{t('Drop audio files to play them. They are not saved.')}</div>
  </div>
{/if}

<div class="toasts" class:under-bar={places === 'top_bar' && !nav.nowPlaying} aria-live="polite" aria-atomic="false">
  <GatheringNotice />
  {#each toasts.items as item (item.id)}
    <p class="toast glass-veil" use:comes={plan().notice.comes} out:leaving={plan().notice.goes} animate:glidesTo>{item.text}</p>
  {/each}
</div>

<input
  bind:this={fileInput}
  class="file-input"
  type="file"
  multiple
  accept="audio/*,.flac,.mp3,.m4a,.aac,.ogg,.oga,.opus,.wav,.lrc,.ttml,.vtt"
  aria-hidden="true"
  tabindex="-1"
  onchange={(event) => {
    const input = event.currentTarget as HTMLInputElement;
    void play([...(input.files ?? [])]);
    input.value = '';
  }}
/>

<style>
  .skip {
    position: absolute;
    left: -9999px;
    top: 8px;
    z-index: 50;
    padding: 8px 12px;
    border-radius: var(--jf-radius-r-md);
    background: var(--jf-cloud);
    color: var(--jf-ink-90);
  }
  .skip:focus {
    left: 8px;
  }
  .shell {
    /* How far the floating capsules reach up from the bottom of the window: the content fades
       out just above them (edge-blur.bottom-height), and its last row can scroll clear of them. */
    --floor: 0px;
    --fade: var(--jf-edge-blur-bottom-height);
    /* The panel beside the pages and its margin: 236 px of glass, 12 px from the window's edge. */
    --side: 248px;
    /* The top bar and its margin over them. */
    --roof: 0px;
    display: grid;
    grid-template-columns: var(--side) minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    height: 100dvh;
  }
  .shell.with-rail {
    --side: 80px;
  }
  .shell.with-bar {
    --side: 0px;
    --top-bar: 56px;
    --roof: calc(max(var(--jf-space-s3), env(safe-area-inset-top)) + var(--top-bar));
    grid-template-columns: minmax(0, 1fr);
  }
  .shell.with-player {
    /* The player bar, 16 px above the bottom. */
    --floor: calc(var(--jf-player-bar-height) + var(--jf-space-s4) + max(0px, env(safe-area-inset-bottom)));
  }
  button:focus-visible,
  a:focus-visible {
    outline: none;
    box-shadow: var(--jf-elevation-focus);
  }
  /* Pages come in from a side or from below; what reaches out of the column meanwhile makes it no wider. */
  .content {
    position: relative;
    min-width: 0;
    overflow: hidden auto;
    padding: max(var(--jf-space-s8), env(safe-area-inset-top)) var(--jf-layout-gutter-fluid)
      calc(var(--floor) + var(--fade) + var(--jf-space-s7));
    outline: none;
  }
  /* The content fades out just above the floating capsules, so nothing reads through them. */
  .with-player .content {
    mask-image: linear-gradient(to top, transparent var(--floor), black calc(var(--floor) + var(--fade)));
  }
  /* Under the top bar the pages start below it, and fade out in 16 px as they scroll up to it, for the
     same reason. */
  .with-bar .content {
    --under-bar: linear-gradient(to bottom, transparent var(--roof), black calc(var(--roof) + var(--jf-space-s4)));
    padding-top: calc(var(--roof) + var(--jf-space-s6));
    scroll-padding-top: calc(var(--roof) + var(--jf-space-s4));
    mask-image: var(--under-bar);
  }
  .with-bar.with-player .content {
    mask-image: var(--under-bar), linear-gradient(to top, transparent var(--floor), black calc(var(--floor) + var(--fade)));
    mask-composite: intersect;
  }
  .back-button {
    margin: 0 0 var(--jf-space-s3) -8px;
  }
  /* A cover on its way between two pages, or between the player and Now Playing. */
  .sky {
    position: fixed;
    inset: 0;
    z-index: 21;
    pointer-events: none;
  }
  :is(.content, .sky) > :global(.flight) {
    position: absolute;
    z-index: 4;
    transform-origin: 0 0;
    box-shadow: var(--jf-elevation-shadow-2);
    pointer-events: none;
  }
  /* The player bar floats over the content column, its ends on the content's own gutters. */
  .dock {
    position: fixed;
    left: var(--side);
    right: 0;
    bottom: max(var(--jf-space-s4), env(safe-area-inset-bottom));
    z-index: 10;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--jf-space-s2);
    padding: 0 var(--jf-layout-gutter-fluid);
    pointer-events: none;
  }
  .player {
    display: flex;
    flex-direction: column;
    align-items: center;
    width: 100%;
    pointer-events: none;
  }
  .banner {
    display: flex;
    align-items: center;
    gap: var(--jf-space-s2);
    width: min(560px, 100%);
    margin: 0;
    padding: var(--jf-space-s2) var(--jf-space-s2) var(--jf-space-s2) var(--jf-space-s4);
    border-radius: var(--jf-radius-r-lg);
    background: var(--jf-cloud);
    color: var(--jf-ink-90);
    font-size: calc(14px * var(--jf-text-scale, 1));
    line-height: 1.4;
    box-shadow:
      inset 0 0 0 1px var(--jf-line-soft),
      var(--jf-elevation-shadow-2);
    pointer-events: auto;
  }
  .banner > :global(svg) {
    flex: none;
    color: var(--jf-warning);
  }
  .banner span {
    flex: 1;
  }
  .tabs {
    display: none;
  }
  .drop {
    position: fixed;
    inset: 0;
    z-index: 40;
    display: grid;
    place-items: center;
    background: var(--jf-scrim);
    pointer-events: none;
  }
  .drop-card {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--jf-space-s3);
    max-width: 320px;
    padding: var(--jf-space-s7);
    border-radius: var(--jf-radius-r-2xl);
    background: var(--jf-cloud);
    color: var(--jf-ink-90);
    font-weight: 600;
    text-align: center;
    box-shadow:
      inset 0 0 0 2px var(--jf-accent),
      var(--jf-elevation-shadow-3);
  }
  .drop-card :global(svg) {
    color: var(--jf-accent-text);
  }
  .toasts {
    position: fixed;
    top: max(var(--jf-space-s4), env(safe-area-inset-top));
    /* From side to side, so that a message has the whole window to be long in, not half of it. */
    inset-inline: var(--jf-space-s4);
    z-index: 45;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--jf-space-s2);
    pointer-events: none;
  }
  .toasts.under-bar {
    top: calc(max(var(--jf-space-s3), env(safe-area-inset-top)) + 56px + var(--jf-space-s3));
  }
  /* As the Mac's: a Veil capsule (glass-veil, with shadow-2) with 13 px medium ink-90 text. Its corners
     are those of the highest message of one line, a finger's button with the space around it: higher ones
     keep them, for a capsule's ends would cut into their words. */
  .toasts :global(.toast) {
    max-width: min(520px, 100%);
    margin: 0;
    padding: var(--jf-space-s2) var(--jf-space-s4);
    border-radius: calc(44px / 2 + var(--jf-space-s2));
    color: var(--jf-ink-90);
    font-size: calc(13px * var(--jf-text-scale, 1));
    font-weight: 500;
  }
  .file-input {
    display: none;
  }

  /* Phones: the tabs a floating Veil capsule at the bottom, the mini-player a capsule above them. */
  @media (max-width: 760px) {
    .shell {
      /* The tab bar: 68 px, 24 px above the bottom. */
      --tabs-top: calc(68px + max(var(--jf-space-s6), env(safe-area-inset-bottom)));
      --floor: var(--tabs-top);
      --side: 0px;
      grid-template-columns: minmax(0, 1fr);
    }
    .shell.with-player {
      --floor: calc(var(--tabs-top) + var(--jf-space-s3) + var(--jf-player-mini-height));
    }
    .content {
      padding: max(var(--jf-space-s5), env(safe-area-inset-top)) var(--jf-space-s4)
        calc(var(--floor) + var(--fade) + var(--jf-space-s4));
    }
    .content,
    .with-player .content {
      mask-image: linear-gradient(to top, transparent var(--floor), black calc(var(--floor) + var(--fade)));
    }
    .dock {
      bottom: calc(var(--tabs-top) + var(--jf-space-s3));
      padding: 0 14px;
    }
    .tabs {
      position: fixed;
      left: 14px;
      right: 14px;
      bottom: max(var(--jf-space-s6), env(safe-area-inset-bottom));
      z-index: 10;
      display: flex;
      justify-content: space-around;
      align-items: center;
      height: 68px;
      padding: 0 6px;
      border-radius: var(--jf-radius-r-full);
    }
    .tabs button {
      flex: 1;
      display: flex;
      flex-direction: column;
      align-items: center;
      gap: 3px;
      min-width: 0;
      min-height: 56px;
      padding: 4px 0 0;
      border: 0;
      border-radius: var(--jf-radius-r-lg);
      background: transparent;
      color: var(--jf-ink-70);
      font: inherit;
      font-size: calc(11px * var(--jf-text-scale, 1));
      font-weight: 600;
      cursor: pointer;
    }
    /* The glyph's capsule, as the Mac's tabs: accent-soft under the chosen place's, nothing else
       (it is not a page action's .pill, whose Mist tile and accent text showed under every glyph). */
    .tabs .tab-pill {
      position: relative;
      display: grid;
      place-items: center;
      width: 54px;
      height: 30px;
      border-radius: 15px;
      transition: background-color var(--jf-motion-dur-1) var(--jf-motion-ease-fluid);
    }
    .tabs button[aria-current] {
      color: var(--jf-accent-text);
    }
    .library-tabs {
      margin-bottom: var(--jf-space-s4);
    }
  }
  @media (max-width: 760px) and (hover: hover) {
    .tabs button:hover:not([aria-current]) .tab-pill {
      background: var(--jf-fill-hover);
    }
  }
</style>

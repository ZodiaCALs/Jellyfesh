<script lang="ts">
  // For You (docs/ui.md, "For You"; ADR-0031 §2): in the sidebar after Home, the sources'
  // recommendations and Because You Played shelves (on phones, a section of Home).
  import ForYouShelves from '../components/ForYouShelves.svelte';
  import RefreshButton from '../components/RefreshButton.svelte';
  import { useApp } from '../lib/app';
  import { t } from '../lib/i18n/index.svelte';

  const app = useApp();
</script>

<section class="page" aria-labelledby="for-you-title">
  <div class="title-row">
    <h1 id="for-you-title" class="page-title">{t('For You')}</h1>
    <!-- Refresh (ADR-0044): every shelf and Because You Played, however new. -->
    <RefreshButton onrefresh={() => app.forYou.refreshEverything()} />
  </div>
  <ForYouShelves />
</section>

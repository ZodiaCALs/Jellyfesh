// The notice of a Shuffle gathering a source's whole list (ADR-0044): "Loading Songs… 1,200 of
// 3,000" with Cancel while more pages are to come, then, for a list longer than the limit,
// "Shuffling the first 5,000 songs.". One gathering at a time: a newer one, Cancel, or anything
// else that replaces the queue stops it.

import { count, t, tn } from '../i18n/index.svelte';
import { toast } from './toast.svelte';

/** A gathering in progress, as the page drives it. */
export interface Run {
  /** Cancel, a newer gathering or another play stopped it. */
  stopped(): boolean;
  /** A page came and more are to come. */
  progress(loaded: number, total: number | null): void;
  /** The list is in; `capped` is the limit when only that many songs play. */
  done(capped: number | null): void;
  /** It ended (the notice goes), however it ended. */
  end(): void;
}

class Gathering {
  /** What the notice says, while a gathering shows one. */
  text = $state<string | null>(null);
  private seq = 0;
  private current = 0;

  /** A gathering begins; the one before stops. */
  begin(): Run {
    const id = ++this.seq;
    this.current = id;
    this.text = null;
    let capped: number | null = null;
    return {
      stopped: () => this.current !== id,
      progress: (loaded, total) => {
        if (this.current !== id) return;
        this.text =
          total !== null && total >= loaded
            ? t('Loading Songs… {loaded} of {total}', { loaded: count(loaded), total: count(Math.min(total, 5000)) })
            : t('Loading Songs… {loaded}', { loaded: count(loaded) });
      },
      done: (limit) => (capped = limit),
      end: () => {
        if (this.current !== id) return;
        this.current = 0;
        this.text = null;
        if (capped !== null) toast(tn('Shuffling the first {n} song.', 'Shuffling the first {n} songs.', capped));
      },
    };
  }

  /** Cancel, or something else replaced the queue: the gathering stops and the queue stays. */
  stop() {
    this.current = 0;
    this.text = null;
  }
}

export const gathering = new Gathering();

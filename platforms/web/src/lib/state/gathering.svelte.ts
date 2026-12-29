// The notice of a source's whole list being gathered (ADR-0044, ADR-0053; docs/busy-sources.md), at the
// window's top: "Loading Songs… 1,200 of 3,000" with Cancel while more pages are to come, and under it what
// the list waits for when its source is busy or out of reach. A list that ends early says how many of its
// songs are in the queue, and why; that goes by itself (GatheringNotice.svelte). For a list longer than the
// limit, "Shuffling the first 5,000 songs." comes last. One gathering at a time: a newer one, Cancel, or
// anything else that replaces the queue stops it.

import { count, t, tn } from '../i18n/index.svelte';
import { toast } from './toast.svelte';

/** The most songs a Shuffle takes, and so the most the notice counts to (ADR-0044). */
const MOST = 5000;

/** Why a source cannot answer just now, as the core's `ListNotice`. */
export type Hold = 'Busy' | 'Unreachable';

/** Whose list is gathered: the source's name, and its words for why it ended early. */
export interface Listed {
  service: string;
  why(error: unknown): Promise<string>;
}

const NOBODY: Listed = { service: '', why: async (error) => (error instanceof Error ? error.message : String(error)) };

/** A gathering in progress, as the page drives it. */
export interface Run {
  /** Cancel, a newer gathering or another play stopped it. */
  stopped(): boolean;
  /** A page came and more are to come. */
  progress(loaded: number, total: number | null): void;
  /** The list waits for its source, until the next page comes. */
  waiting(hold: Hold): void;
  /** The list ends here for `error`, with this many of its songs. */
  early(loaded: number, total: number | null, error: unknown): void;
  /** The list is in; `capped` is the limit when only that many songs play. */
  done(capped: number | null): void;
  /** It ended (the notice goes), however it ended. */
  end(): void;
}

/** What the notice shows. */
export interface GatherNotice {
  /** Its songs so far, 0 while nothing came, and how many it has when the source says. */
  loaded: number;
  total: number | null;
  service: string;
  hold: Hold | null;
  /** Why the list ended early: there is nothing to cancel any more. */
  ended: string | null;
}

/** The notice's first line and the one under it. */
export function noticeLines({ loaded, total, service, hold, ended }: GatherNotice): { first: string | null; second: string | null } {
  const of = total !== null && total >= loaded ? count(Math.min(total, MOST)) : null;
  if (ended !== null) {
    return {
      first:
        of !== null
          ? t('{loaded} of {total} songs are in the queue.', { loaded: count(loaded), total: of })
          : tn('{n} song is in the queue.', '{n} songs are in the queue.', loaded),
      second: ended,
    };
  }
  let first: string | null = null;
  if (loaded > 0) {
    first =
      of !== null ? t('Loading Songs… {loaded} of {total}', { loaded: count(loaded), total: of }) : t('Loading Songs… {loaded}', { loaded: count(loaded) });
  }
  switch (hold) {
    case 'Busy':
      return { first, second: t('{service} is busy. The rest will load by itself.', { service }) };
    case 'Unreachable':
      return { first, second: t('{service} can’t be reached. The rest will load by itself.', { service }) };
    default:
      return { first, second: null };
  }
}

class Gathering {
  /** The notice, while there is one. */
  notice = $state.raw<GatherNotice | null>(null);
  /** What screen readers hear: new words as they come, not every count. */
  said = $state('');
  private seq = 0;
  private current = 0;
  /** Whose notice may show: a list that ended early still says so after its end. */
  private shown = 0;

  /** The notice's first line. */
  get text(): string | null {
    return this.notice ? noticeLines(this.notice).first : null;
  }

  private show(notice: GatherNotice | null) {
    const before = this.notice;
    this.notice = notice;
    if (!notice) {
      this.said = '';
      return;
    }
    const { first, second } = noticeLines(notice);
    if (notice.ended !== null) this.said = [first, second].join(' ');
    else if (notice.hold !== null && notice.hold !== before?.hold) this.said = second ?? '';
    else if (!before) this.said = first ?? '';
  }

  /** A gathering begins; the one before stops. */
  begin({ service, why }: Listed = NOBODY): Run {
    const id = ++this.seq;
    this.current = id;
    this.shown = id;
    this.show(null);
    let capped: number | null = null;
    const live = () => this.current === id;
    return {
      stopped: () => !live(),
      progress: (loaded, total) => {
        if (live()) this.show({ loaded, total, service, hold: null, ended: null });
      },
      waiting: (hold) => {
        if (live()) this.show({ ...(this.notice ?? { loaded: 0, total: null, service, ended: null }), hold });
      },
      early: (loaded, total, error) => {
        if (!live()) return;
        void why(error).then((ended) => {
          if (this.shown === id) this.show({ loaded, total, service, hold: null, ended });
        });
      },
      done: (limit) => (capped = limit),
      end: () => {
        if (!live()) return;
        this.current = 0;
        this.show(null);
        if (capped !== null) toast(tn('Shuffling the first {n} song.', 'Shuffling the first {n} songs.', capped));
      },
    };
  }

  /** Cancel, or something else replaced the queue: the gathering stops and the queue stays. */
  stop() {
    this.current = 0;
    this.close();
  }

  /** The notice of a list that ended early goes. */
  close() {
    this.shown = 0;
    this.show(null);
  }
}

export const gathering = new Gathering();

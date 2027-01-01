<script lang="ts">
  // A line whose words have times, word by word (docs/ui.md, "The lyrics' menu, and words one by one"): drawn
  // from the same boxes before it is sung, while and after, so that only the colours of its words and their
  // places change and its layout never does (ADR-0051). Each word with the text that touches it is a box of its
  // own, which rises as the word begins; what may not be parted at the end of a row stays together
  // (lyricUnits). The word being sung fills in the time it has left (app.css, jf-sweep-*); one that is held is
  // drawn letter by letter, and its letters swell one after another while the light goes through them. All of
  // it is colour and transforms, by CSS animations: no script runs while a word is sung.
  import type { Line } from '../lib/core/types';
  import { type LyricAtom, letters, type LyricPiece, lyricPieces, lyricUnits, standApart } from '../lib/drawing/lyricPieces';
  import { letterSpots, swells, type WordLight } from '../lib/drawing/wordLight';
  import { plan } from '../lib/motion';

  interface Sung {
    /** The word that began last, and how much of it is sung (0 to 1); null before the first. */
    word: number | null;
    progress: number;
    /** How long it still has (ms of wall time), while the song goes on. */
    remainingMs: number;
    running: boolean;
    /** Another number with every drawing, so that a fill starts again from where its word is. */
    parity: number;
  }

  let {
    line,
    light,
    font,
    spacing = 0,
    sung = null,
    left = null,
    held = () => false,
    lengthOf = () => 0,
  }: {
    line: Line;
    light: WordLight;
    /** The lyrics' font and weight, as `letterSpots` takes them, and the room between letters (em). */
    font: string;
    spacing?: number;
    /** What is sung of it, while it is the line being sung. */
    sung?: Sung | null;
    /** The line just left: how many of its words were over, and how much of the next one was sung. */
    left?: { over: number; progress: number } | null;
    /** Whether a word is a long note, and how long a word is (ms of the song). */
    held?: (word: number) => boolean;
    lengthOf?: (word: number) => number;
  } = $props();

  const units = $derived(lyricUnits(lyricPieces(line)));
  const layered = $derived(sung !== null || left !== null);

  /** Whether a word is over; the text before the first one always is, and a line that lights whole. */
  function over(word: number): boolean {
    if (word < 0 || light.light === 'line') return true;
    return sung?.word != null && (word < sung.word || (word === sung.word && (sung.progress >= 1 || light.light === 'word')));
  }

  const current = (piece: LyricPiece) => sung !== null && piece.timed && piece.word === sung.word && !over(piece.word);
  const filling = (piece: LyricPiece) => current(piece) && sung!.running && sung!.remainingMs > 0;

  /** How much of a piece is sung. */
  function share(piece: LyricPiece): number {
    if (sung) return over(piece.word) ? 1 : current(piece) ? sung.progress : 0;
    if (!left || light.light === 'line' || piece.word < left.over) return 1;
    return piece.timed && piece.word === left.over ? left.progress : 0;
  }

  /** Whether a box is up: its word has begun. */
  const up = (atom: LyricAtom) => light.rises && sung !== null && (atom.word < 0 || (sung.word !== null && atom.word <= sung.word));

  /** A word's letters in their places, where they are drawn apart: a long note of letters that stand alone. */
  function apart(piece: LyricPiece) {
    if (!light.grows || !piece.timed || !held(piece.word) || line.direction === 'rtl' || !standApart(piece.text)) return null;
    const spots = letterSpots(letters(piece.text), font, spacing);
    const last = spots[spots.length - 1];
    return { spots, width: last.x + last.width };
  }

  /** When the letters of the word being sung swell, counted from now. */
  function swelling(piece: LyricPiece, count: number) {
    const ms = lengthOf(piece.word);
    if (!current(piece) || !sung || ms <= 0) return null;
    const { at, each } = swells(count, ms, plan().word?.letter ?? 1);
    return { at: at.map((start) => start - sung.progress * ms), each };
  }
</script>

{#snippet word(piece: LyricPiece)}
  {@const sweeping = filling(piece)}
  {@const own = apart(piece)}
  <span
    class="word"
    class:layered={layered && !own}
    class:held={layered && own}
    class:sung={sung !== null && over(piece.word)}
    class:current={current(piece)}
    class:sweeping
    style:--from={layered ? share(piece).toFixed(3) : undefined}
    style:--wide={own ? own.width.toFixed(4) : undefined}
    style:--ms={sweeping ? `${Math.round(sung!.remainingMs)}ms` : undefined}
    style:animation-name={sweeping ? `jf-${own ? 'light' : 'sweep'}-${sung!.parity % 2}` : undefined}
    >{#if own}{@const swell = swelling(piece, own.spots.length)}{#each own.spots as spot, index (index)}<span
          class="letter"
          class:swells={swell !== null}
          class:paused={swell !== null && !sung!.running}
          style:--x={spot.x.toFixed(4)}
          style:margin-inline-start={spot.kern ? `${spot.kern.toFixed(4)}em` : undefined}
          style:animation-duration={swell ? `${Math.round(swell.each)}ms` : undefined}
          style:animation-delay={swell ? `${Math.round(swell.at[index])}ms` : undefined}>{spot.text}</span
        >{/each}{:else}{piece.text}{/if}</span
  >
{/snippet}

{#snippet box(atom: LyricAtom)}<span
    class="atom"
    class:up={up(atom)}
    style:--up={up(atom) ? `${Math.round(Math.max(plan().word?.least ?? 0, atom.word < 0 ? 0 : lengthOf(atom.word)))}ms` : undefined}
    >{#each atom.parts as piece, p (p)}{@render word(piece)}{/each}</span
  >{/snippet}

{#each units as unit, u (u)}{#if 'space' in unit}{unit.space}{:else if unit.atoms.length === 1}{@render box(unit.atoms[0])}{:else}<span
      class="unit"
      >{#each unit.atoms as atom, a (a)}{@render box(atom)}{/each}</span
    >{/if}{/each}

<style>
  /* Boxes of their own in the line, at all times: no row breaks otherwise while they move. One too long for a
     row breaks inside. */
  .unit,
  .atom {
    display: inline-block;
    max-width: 100%;
  }
  /* A word goes up as it begins, over its own length, and comes down with its line's colours. */
  .atom {
    transition: translate var(--lyrics-change) var(--jf-motion-ease-fluid);
  }
  .atom.up {
    translate: 0 var(--mv-word-rise);
    transition-duration: var(--up);
  }
  .word {
    line-height: inherit;
  }
  /* The sung part of a word lies over the unsung one, and ends in Gradual Change's soft edge, so the
     sweep reads as light moving through the word (app.css, jf-sweep-*). The room above and below only
     lets tall letters keep their tips: it is outside the line's own height. */
  .word.layered {
    --towards: 90deg;
    padding-block: 0.15em;
    color: transparent;
    background-image:
      linear-gradient(var(--towards), var(--lyrics-lit) calc(100% - var(--lyrics-edge)), transparent 100%),
      linear-gradient(var(--lyrics-unsung), var(--lyrics-unsung));
    background-repeat: no-repeat;
    background-size:
      calc((100% + var(--lyrics-edge)) * var(--from)) 100%,
      100% 100%;
    -webkit-background-clip: text;
    background-clip: text;
  }
  /* A right-to-left word fills from its right. */
  :global([dir='rtl']) .word.layered {
    --towards: 270deg;
    background-position: 100% 0;
  }
  .word.sweeping {
    animation-duration: var(--ms);
    animation-timing-function: linear;
    animation-fill-mode: forwards;
  }
  /* A long note: each letter has its part of the same light, which ends `--lit` of the word's width and the soft
     edge from its start (app.css, jf-light-*). */
  .word.held {
    --lit: var(--from);
  }
  .letter {
    display: inline-block;
    transform-origin: 50% 80%;
  }
  .held > .letter {
    --end: calc((var(--wide) * 1em + var(--lyrics-edge)) * var(--lit) - var(--x) * 1em);
    margin-block: -0.15em;
    padding-block: 0.15em;
    color: transparent;
    background-image:
      linear-gradient(90deg, var(--lyrics-lit) calc(var(--end) - var(--lyrics-edge)), transparent var(--end)),
      linear-gradient(var(--lyrics-unsung), var(--lyrics-unsung));
    -webkit-background-clip: text;
    background-clip: text;
  }
  .letter.swells {
    animation: jf-swell 1ms cubic-bezier(0.37, 0, 0.63, 1) both;
  }
  .letter.paused {
    animation-play-state: paused;
  }
  @keyframes jf-swell {
    50% {
      scale: var(--mv-word-grow);
    }
  }
</style>

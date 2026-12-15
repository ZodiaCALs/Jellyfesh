// The welcome guide's words for each build and when it opens by itself (ADR-0042).

import { describe, expect, it } from 'vitest';
import { address, opensAtStart, proLines } from '../../src/lib/welcome';

describe('the welcome guide', () => {
  it('says how Pro is unlocked in this build', () => {
    // Jellyfesh Web: a code, and the app stores' copies sell Pro in their store.
    expect(proLines({ preview: false, codes: true })).toEqual(['code', 'storeCopies']);
    expect(proLines({ preview: false, codes: true, stores: [] })).toEqual(['code', 'storeCopies']);
    // A build sold in a store that takes no code, and one that takes codes too.
    expect(proLines({ preview: false, codes: false, stores: ['AppStore'] })).toEqual(['store']);
    expect(proLines({ preview: false, codes: true, stores: ['MicrosoftStore'] })).toEqual(['code', 'store']);
    // Pro Preview: free, nothing to unlock.
    expect(proLines({ preview: true, codes: true })).toEqual(['preview']);
  });

  it('opens by itself until it has been seen, but not in test runs unless asked', () => {
    expect(opensAtStart(false, '')).toBe(true);
    expect(opensAtStart(false, '?lang=ja')).toBe(true);
    expect(opensAtStart(true, '')).toBe(false);
    expect(opensAtStart(false, '?e2e')).toBe(false);
    expect(opensAtStart(false, '?e2e&welcome')).toBe(true);
    expect(opensAtStart(true, '?e2e&welcome')).toBe(false);
  });

  it('shows the address Jellyfesh Web runs from, without its query or fragment', () => {
    expect(address('https://zodiacals.github.io/Jellyfesh/app/?e2e#settings')).toBe('https://zodiacals.github.io/Jellyfesh/app/');
    expect(address('http://localhost:4173/')).toBe('http://localhost:4173/');
    expect(address('not an address')).toBe('');
  });
});

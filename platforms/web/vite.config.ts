import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vitest/config';
import { opening } from './scripts/opening.mjs';

// Relative URLs everywhere (`base: './'`): the same build runs at /app/ on the website, at the
// root of a server, or in any folder someone hosts it in.
export default defineConfig({
  base: './',
  plugins: [svelte(), opening()],
  build: {
    target: 'es2022',
    outDir: 'dist',
    assetsInlineLimit: 0,
    sourcemap: false,
    reportCompressedSize: false,
  },
  worker: {
    format: 'es',
  },
  test: {
    include: ['tests/unit/**/*.test.ts'],
    environment: 'node',
    // The tokens are read as text too (src/lib/tokens.ts); vitest leaves style sheets empty otherwise.
    css: { include: /tokens\.css/ },
  },
});

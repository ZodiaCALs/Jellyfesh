// The design tokens as the page's script reads them: the text the build wrote from design/tokens.json
// (`cargo xtask tokens --target css`), the same custom properties the styles use, so neither has a number
// of its own.

import text from '../../generated/tokens.css?raw';

const values = new Map([...text.matchAll(/--jf-([a-z0-9-]+):\s*([^;]+);/g)].map(([, name, value]) => [name, value.trim()]));

/** The value of a token (`movement-page-rise`), as the styles have it. */
export function token(name: string): string {
  const value = values.get(name);
  if (value === undefined) throw new Error(`no token ${name}`);
  return value;
}

/** A token that is a number, a length (px) or a time (ms), without its unit. */
export function amount(name: string): number {
  const value = Number.parseFloat(token(name));
  if (!Number.isFinite(value)) throw new Error(`token ${name} is no number: ${token(name)}`);
  return value;
}

/** A curve (`cubic-bezier(…)`), its four numbers. */
export function bezier(name: string): [number, number, number, number] {
  const numbers = /cubic-bezier\(([^)]+)\)/.exec(token(name))?.[1].split(',').map(Number);
  if (numbers?.length !== 4 || !numbers.every(Number.isFinite)) throw new Error(`token ${name} is no curve: ${token(name)}`);
  return numbers as [number, number, number, number];
}

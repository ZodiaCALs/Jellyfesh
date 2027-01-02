// What a plugin and the host say, in the person's language (plugin API 1.8): the words come from the package
// (`PackageInfo.messages`, read by the plugin worker's reader, here on the official Subsonic package) and from the
// host's own, and reach the page through the core's real exports: an error's text, a sign-in's steps and the
// reason a song does not play.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import * as sandbox from '../../generated/wasm/jf_web_sandbox.js';
import type { FlowAction, PackageInfo } from '../../src/lib/core/types';
import { CallError, type Plugin } from '../../src/lib/plugins/host';
import { explain } from '../../src/lib/state/sources.svelte';

const file = (path: string) => readFileSync(fileURLToPath(new URL(`../../${path}`, import.meta.url)));
let info: PackageInfo;

beforeAll(() => {
  jf.initSync({ module: file('generated/wasm/jf_web_bg.wasm') });
  sandbox.initSync({ module: file('generated/wasm/jf_web_sandbox_bg.wasm') });
  const read = new sandbox.Package(file('public/plugins/org.jellyfesh.subsonic.jfpkg'));
  info = JSON.parse(read.info()) as PackageInfo;
  read.free();
});

/** The source of the package, speaking `language`. */
function speaking(language: string) {
  const source = new jf.Source(info.id, info.name, JSON.stringify(info.allow), '{}', JSON.stringify(info.content_policy), JSON.stringify(info.links ?? null));
  source.speak(JSON.stringify(info.messages), language);
  return source;
}

describe('messages in the person’s language', () => {
  it('come from the package, and from the host where it has none', () => {
    expect(Object.keys(info.messages ?? {}).sort()).toEqual(['ja', 'zh-Hans', 'zh-Hant']);
    const ja = speaking('ja');
    expect(ja.say('The server did not accept this API key.')).toBe('サーバーがこの API キーを受け付けませんでした。');
    // The host's: what its requests failed with, also inside a plugin's text.
    expect(ja.say('not found')).not.toBe('not found');
    // Neither's: as it is, as in English.
    expect(ja.say('Something nobody translated')).toBe('Something nobody translated');
    expect(speaking('en').say('The server did not accept this API key.')).toBe('The server did not accept this API key.');
    // The app's language may name a region.
    expect(speaking('zh-Hant-TW').say('Password')).toBe('密碼');
  });

  it('word an error where it is shown, which itself stays English', async () => {
    const source = speaking('zh-Hans');
    const plugin = { name: 'Subsonic', networkError: null, settings: {}, info, say: (text: string) => source.say(text) } as unknown as Plugin;
    const error = new CallError('plugin', 'Enter an API key.', { InvalidInput: 'Enter an API key.' });
    const said = await explain(error, plugin);
    expect(said).not.toBe(error.message);
    expect(said).toBe(source.say('Enter an API key.'));
    expect(error.message).toBe('Enter an API key.');
  });

  it('are what a sign-in shows', () => {
    const machine = new jf.SignIn('PasswordExchange', 'f1', JSON.stringify(info.allow), '{}', false).speak(speaking('ja'));
    expect((JSON.parse(machine.start()) as FlowAction).next).toBe('call');
    const answer = {
      step: {
        AskFields: [{ name: 'user', label: 'User Name', kind: 'Text', secret: false, required: true, placeholder: null, help: null }],
      },
      state: '',
      poll_after_ms: null,
    };
    const form = JSON.parse(machine.reply(JSON.stringify(answer), undefined, 1_000)) as FlowAction;
    expect(form).toMatchObject({ next: 'form', step: { AskFields: { fields: [{ label: 'ユーザー名' }] } } });
    machine.free();
  });
});

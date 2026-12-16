// This browser as Jellyfesh Web describes it to the Jellyfesh Pro server (ADR-0043 §2): the system
// and the browser, with the device's model where the browser gives one (Android). User-Agent Client
// Hints where the browser has them (Chromium browsers), else the user agent string, read roughly
// (Firefox and Safari). Never the device's name: browsers don't give it, and it isn't asked for.

export interface DeviceDescription {
  /** "Windows 11", "macOS 15.2", "Android 15", "Linux", "iOS". */
  os: string;
  /** "Chrome 131", "Pixel 9 · Chrome 131", "Firefox 133". */
  model: string;
}

interface Brand {
  brand: string;
  version: string;
}

interface UserAgentData {
  brands?: Brand[];
  platform?: string;
  getHighEntropyValues?: (hints: string[]) => Promise<{ platformVersion?: string; model?: string; fullVersionList?: Brand[] }>;
}

export interface NavigatorLike {
  userAgent: string;
  userAgentData?: UserAgentData;
}

/** The brands browsers add to keep sites honest, and the engine every Chromium browser names. */
const FILLER = /not.?a.?brand|^chromium$/i;
const SHORT: Record<string, string> = { 'Google Chrome': 'Chrome', 'Microsoft Edge': 'Edge' };

/** "Chrome 131" from the brands; the engine (Chromium) only when it is all there is. */
function browserOf(brands: Brand[] | undefined): string {
  const real = (brands ?? []).filter((b) => !/not.?a.?brand/i.test(b.brand));
  const named = real.find((b) => !FILLER.test(b.brand)) ?? real[0];
  if (!named) return '';
  return `${SHORT[named.brand] ?? named.brand} ${named.version.split('.')[0]}`.trim();
}

/** The system from Client Hints: Windows 11 is platform version 13 and later (Microsoft's rule). */
function systemOf(platform: string, version: string): string {
  const parts = version.split('.').filter((p) => p !== '');
  switch (platform) {
    case 'Windows': {
      const major = Number(parts[0] ?? 0);
      return major >= 13 ? 'Windows 11' : major > 0 ? 'Windows 10' : 'Windows';
    }
    case 'macOS':
      return parts.length ? `macOS ${parts.slice(0, parts[2] && parts[2] !== '0' ? 3 : 2).join('.')}` : 'macOS';
    case 'Android':
      return parts.length ? `Android ${parts[0]}` : 'Android';
    case 'Chrome OS':
      return 'ChromeOS';
    default:
      return platform || '';
  }
}

/** A rough reading of the user agent string, for browsers without Client Hints. */
export function describeUserAgent(userAgent: string): DeviceDescription {
  const ua = userAgent;
  let os = '';
  let m: RegExpMatchArray | null;
  if ((m = ua.match(/Android (\d+)/))) os = `Android ${m[1]}`;
  else if (/iPad/.test(ua)) os = 'iPadOS';
  else if (/iPhone|iPod/.test(ua)) os = 'iOS';
  else if (/Windows NT/.test(ua)) os = 'Windows';
  else if (/CrOS/.test(ua)) os = 'ChromeOS';
  else if (/Mac OS X|Macintosh/.test(ua)) os = 'macOS';
  else if (/Linux/.test(ua)) os = 'Linux';
  let browser = '';
  if ((m = ua.match(/Firefox\/(\d+)/))) browser = `Firefox ${m[1]}`;
  else if ((m = ua.match(/Edg\/(\d+)/))) browser = `Edge ${m[1]}`;
  else if ((m = ua.match(/Chrome\/(\d+)/))) browser = `Chrome ${m[1]}`;
  else if ((m = ua.match(/Version\/(\d+)[\d.]* (?:Mobile\/\S+ )?Safari\//))) browser = `Safari ${m[1]}`;
  return { os, model: browser };
}

/** This browser, from Client Hints when there are some. */
export async function describeDevice(nav: NavigatorLike | undefined = globalThis.navigator as NavigatorLike | undefined): Promise<DeviceDescription> {
  if (!nav) return { os: '', model: '' };
  const data = nav.userAgentData;
  if (!data?.platform) return describeUserAgent(nav.userAgent ?? '');
  let high: Awaited<ReturnType<NonNullable<UserAgentData['getHighEntropyValues']>>> = {};
  try {
    high = (await data.getHighEntropyValues?.(['platformVersion', 'model', 'fullVersionList'])) ?? {};
  } catch {
    // The browser may refuse: the low-entropy hints still say the system and the browser.
  }
  const browser = browserOf(high.fullVersionList ?? data.brands);
  const model = [high.model?.trim(), browser].filter(Boolean).join(' · ');
  return { os: systemOf(data.platform, high.platformVersion ?? ''), model };
}

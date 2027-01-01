// The words the owner sends with an account's name and password (ADR-0057 §3): what to install, where
// to sign in, and the two to enter, in the language of the person who gets them. Places and buttons are
// called as the apps call them in that language (docs/translations.md).

/** The languages the words can be in, each by its own name. */
export const LANGUAGES = { en: 'English', ja: '日本語', 'zh-Hans': '简体中文', 'zh-Hant': '繁體中文' };

/** The first version of Jellyfesh that signs in. */
const SINCE = '0.2.0';

const WORDS = {
  en: {
    made: 'Here is your Jellyfesh Pro account.',
    install: `1. Install Jellyfesh ${SINCE} or later: {download}`,
    browser: '   Or use it in your browser: {app}',
    open: '2. Open Settings › Extensions › Jellyfesh Pro and choose Sign In…',
    enter: '3. Enter these two:',
    changed: 'Your Jellyfesh Pro account has a new password.',
    again: 'In Jellyfesh, open Settings › Extensions › Jellyfesh Pro, choose Sign In… and enter:',
    name: 'Account Name: ',
    password: 'Password: ',
    own: 'Once you are signed in, choose a password of your own there.',
  },
  ja: {
    made: 'Jellyfesh Pro のアカウントを用意しました。',
    install: `1. Jellyfesh ${SINCE} 以降をインストールしてください：{download}`,
    browser: '   ブラウザで使うこともできます：{app}',
    open: '2. 「設定 › 拡張機能 › Jellyfesh Pro」を開き、「サインイン…」を選びます。',
    enter: '3. 次の 2 つを入力します。',
    changed: 'Jellyfesh Pro のアカウントのパスワードが新しくなりました。',
    again: 'Jellyfesh で「設定 › 拡張機能 › Jellyfesh Pro」を開き、「サインイン…」を選んで、次の 2 つを入力してください。',
    name: 'アカウント名：',
    password: 'パスワード：',
    own: 'サインインしたら、同じ場所で自分のパスワードに変えてください。',
  },
  'zh-Hans': {
    made: '这是你的 Jellyfesh Pro 账号。',
    install: `1. 安装 Jellyfesh ${SINCE} 或更高版本：{download}`,
    browser: '   也可以在浏览器中使用：{app}',
    open: '2. 打开“设置 › 扩展 › Jellyfesh Pro”，选择“登录…”。',
    enter: '3. 输入以下两项：',
    changed: '你的 Jellyfesh Pro 账号有了新密码。',
    again: '在 Jellyfesh 中打开“设置 › 扩展 › Jellyfesh Pro”，选择“登录…”，然后输入：',
    name: '账号名：',
    password: '密码：',
    own: '登录后，请在同一位置改成自己的密码。',
  },
  'zh-Hant': {
    made: '這是你的 Jellyfesh Pro 帳號。',
    install: `1. 安裝 Jellyfesh ${SINCE} 或更新版本：{download}`,
    browser: '   也可以在瀏覽器中使用：{app}',
    open: '2. 開啟「設定 › 延伸功能 › Jellyfesh Pro」，選擇「登入…」。',
    enter: '3. 輸入以下兩項：',
    changed: '你的 Jellyfesh Pro 帳號有了新密碼。',
    again: '在 Jellyfesh 中開啟「設定 › 延伸功能 › Jellyfesh Pro」，選擇「登入…」，然後輸入：',
    name: '帳號名稱：',
    password: '密碼：',
    own: '登入後，請在同一位置改成自己的密碼。',
  },
};

/**
 * The words to send, in `language`: for an account that was just made, or, with `again`, for one that
 * got a new password. `site` is the website's address, where Jellyfesh is downloaded and Jellyfesh Web
 * runs.
 */
export function letter(language, { name, password, site, again = false }) {
  const words = WORDS[language];
  const two = [words.name + name, words.password + password];
  const lines = again
    ? [words.changed, '', words.again, '', ...two]
    : [words.made, '', words.install.replace('{download}', `${site}download.html`), words.browser.replace('{app}', `${site}app/`), words.open, words.enter, '', ...two];
  return [...lines, '', words.own].join('\n');
}

# Sign In This Device in the apps (v0.1.2)

For whoever works on one of the apps: what the core says when a Jellyfesh Pro
code should sign its device in, when an app shows the offer, its words in four
languages, and the calls. Why it is so:
[ADR-0054](adr/0054-pro-sessions-and-the-control-panel.md).

The owner's signed list of codes can name a Pro server. Devices whose code was
entered earlier were told that a check sends nothing about them, so no app signs
one in by itself: it **asks once**, says what is kept, and sends nothing until the
person agrees. The rules, the 14 days and every request are the core's. An app
shows what `ProSnapshot` says and sends two commands.

## What the core says

`ProSnapshot::sign_in` is there while there is something to offer, and gone once this
device is signed in, the code is removed, the switch in the owner's panel is off,
Pro is a preview or comes from a store, or there is no server.

| `ProSignIn` | |
|---|---|
| `until_ms` | when Pro pauses unless this device signs in: `{date}` below |
| `needed` | Pro is paused until it does: that day has come, or the code was entered when the list named a server already |
| `prompt` | the person hasn't seen the offer: show the dialog now, by itself |
| `signing_in` | the sign-in runs: the button reads "Signing In…", and Not Now stays |
| `error`, `devices_in_use` | why the last try failed, in Enter Code's words |
| `code_needed` | the code is not in the keystore any more: open Enter Code instead, which signs this device in |

With `needed`, `active` is false and `code.state` is `Paused`: say the line for it below,
whatever `problem` says.

## When to show what

1. **The dialog, by itself**, as soon as `prompt` is true: after the first-launch
   guides (Welcome Guide, Plugin Guide), never over another dialog, never while Now
   Playing is being opened, and never more than once: closing it in any way is Not
   Now. Nothing waits for it, and nothing is dimmed but what a dialog always dims.
2. **Settings › Extensions › Jellyfesh Pro**, while `sign_in` is there: the button
   **Sign In This Device…** opens the same dialog. The status line is the paused one
   below when `needed`; else the usual line, and under it "Sign in this device by
   {date} to keep Pro on."
3. **The Pro sheet** (opened from a Pro feature while Pro is off): with `needed`, the
   paused line and **Sign In This Device…** come before Enter Code…
4. **After Enter Code.** A code that was kept no longer means that Pro is on. When the
   command has finished: `active`, then "Jellyfesh Pro is on." as today; else
   `sign_in` is there with `prompt`, so close Enter Code and the dialog shows (words for
   `needed`).
5. **What a code sends.** `signs_in` can change while the app runs (the list names a
   server), so choose the note under Enter Code… by it each time. Show the note in the
   Enter Code sheet as well: people read there what the sign-in keeps before they
   enter a code. The note for `signs_in` false gets one more sentence, below.

The dialog's button sends `SignInDevice`; Not Now, Esc, Back and a tap outside send
`PutOffSignIn`. The dialog closes by itself when `sign_in` is gone. When a try fails it
stays and shows the error above its buttons. With `code_needed` it closes and Enter
Code opens. The command also fails with the same reason: don't show that one
twice.

## The words

New texts, all in the dialog unless a place is named. `{date}` is the platform's medium
date of `until_ms`.

| | English | 日本語 | 简体中文 | 繁體中文 |
|---|---|---|---|---|
| Title and button | Sign In This Device | このデバイスでサインイン | 在此设备上登录 | 在此裝置上登入 |
| Why | Your Jellyfesh Pro code now signs in the devices it is used on, so that the seller can see and limit where it is used. | お使いの Jellyfesh Pro のコードは、使うデバイスでサインインするようになりました。販売者が、コードがどこで使われているかを確認し、デバイスの数を制限できるようにするためです。 | 你的 Jellyfesh Pro 激活码现在需要在使用它的设备上登录，以便卖家查看并限制它的使用范围。 | 你的 Jellyfesh Pro 啟用碼現在需要在使用它的裝置上登入，以便賣家查看並限制它的使用範圍。 |
| What is kept | If you sign in, the Jellyfesh Pro server keeps this device’s system and model, the Jellyfesh version, the IP address and the place it suggests, and the times of the first sign-in and the last check, and it counts how often the code is used each day. It never gets the code itself or anything about your music. | サインインすると、Jellyfesh Pro サーバーは、このデバイスのシステムとモデル、Jellyfesh のバージョン、IP アドレスとそこから推定される場所、最初のサインインと最後の確認の日時を保存し、コードが 1 日に何回使われたかを数えます。コードそのものや音楽に関する情報は送られません。 | 登录后，Jellyfesh Pro 服务器会保存此设备的系统和型号、Jellyfesh 版本、IP 地址及其对应的大致位置，以及首次登录和最后一次检查的时间，并统计激活码每天的使用次数。它绝不会收到激活码本身，也不会收到任何关于你的音乐的信息。 | 登入後，Jellyfesh Pro 伺服器會保存此裝置的系統和型號、Jellyfesh 版本、IP 位址及其對應的大概位置，以及首次登入和最後一次檢查的時間，並統計啟用碼每天的使用次數。它絕不會收到啟用碼本身，也不會收到任何關於你的音樂的資訊。 |
| Until when (`needed` false) | Jellyfesh Pro stays on until {date} without it, then pauses until you sign in. Your music and everything else go on as before. | サインインしなくても、Jellyfesh Pro は {date} までオンのままです。その後は、サインインするまで一時停止します。音楽もほかの機能も、これまでどおり使えます。 | 不登录的话，Jellyfesh Pro 将保持开启至 {date}，之后会暂停，直到你登录。你的音乐和其他功能都照常使用。 | 不登入的話，Jellyfesh Pro 將保持開啟至 {date}，之後會暫停，直到你登入。你的音樂和其他功能都照常使用。 |
| The same (`needed` true) | Jellyfesh Pro is paused until you sign in. Your music and everything else go on as before. | サインインするまで、Jellyfesh Pro は一時停止しています。音楽もほかの機能も、これまでどおり使えます。 | 在你登录之前，Jellyfesh Pro 会暂停。你的音乐和其他功能都照常使用。 | 在你登入之前，Jellyfesh Pro 會暫停。你的音樂和其他功能都照常使用。 |
| The button while it runs | Signing In… | サインイン中… | 正在登录… | 正在登入… |
| The other button (there already) | Not Now | 今はしない | 以后再说 | 稍後再說 |
| Settings, the Pro sheet: button | Sign In This Device… | このデバイスでサインイン… | 在此设备上登录… | 在此裝置上登入… |
| Settings, the Pro sheet: status line (`needed`) | Pro is paused: sign in this device to use your code. | Pro は一時停止中です。コードを使うには、このデバイスでサインインしてください。 | Pro 已暂停：请在此设备上登录，以使用你的激活码。 | Pro 已暫停：請在此裝置上登入，以使用你的啟用碼。 |
| Settings, under the status line (not `needed`) | Sign in this device by {date} to keep Pro on. | Pro をオンのままにするには、{date} までにこのデバイスでサインインしてください。 | 请在 {date} 前在此设备上登录，以保持 Pro 开启。 | 請在 {date} 前在此裝置上登入，以保持 Pro 開啟。 |
| Settings, Enter Code: the note while `signs_in` is false (replaces the one there) | Jellyfesh checks a code by downloading the public list of valid codes; it sends nothing about you or the code. If the code signs devices in, Jellyfesh asks you first. | Jellyfesh は、有効なコードの公開一覧をダウンロードしてコードを確認します。あなたやコードに関する情報は何も送信しません。コードがデバイスでのサインインを必要とする場合は、先に確認します。 | Jellyfesh 通过下载公开的有效激活码列表来检查激活码，不会发送任何关于你或激活码的信息。如果激活码需要在设备上登录，Jellyfesh 会先询问你。 | Jellyfesh 透過下載公開的有效啟用碼清單來檢查啟用碼，不會傳送任何關於你或啟用碼的資訊。如果啟用碼需要在裝置上登入，Jellyfesh 會先詢問你。 |
| Welcome Guide, Privacy, while `signs_in` is false (replaces the one there) | A Pro code is checked against a public list on GitHub. The check sends no code and nothing that identifies you; without a code, nothing is downloaded. If the code signs devices in, Jellyfesh asks you first. | Pro のコードは GitHub 上の公開一覧と照合されます。確認ではコードも、あなたを識別する情報も送信しません。コードがなければ、何もダウンロードされません。コードがデバイスでのサインインを必要とする場合は、先に確認します。 | Pro 激活码会与 GitHub 上的公开列表核对。检查时不会发送激活码，也不会发送任何能识别你的信息；没有激活码时，不会下载任何内容。如果激活码需要在设备上登录，Jellyfesh 会先询问你。 | Pro 啟用碼會與 GitHub 上的公開清單核對。檢查時不會傳送啟用碼，也不會傳送任何能識別你的資訊；沒有啟用碼時，不會下載任何內容。如果啟用碼需要在裝置上登入，Jellyfesh 會先詢問你。 |

The installers' guides say the Welcome Guide's sentence too
(`tools/release/install_guide.py`, `privacy_code`; run the script after changing it), and its
test holds them to Jellyfesh Web's catalogue: change both together.

## The calls

**Rust** (Linux; `jf_core`):

```rust
if let Some(offer) = &snapshot.pro.sign_in {
    if offer.prompt { /* the dialog */ }
}
core.send(Command::SignInDevice);
core.send(Command::PutOffSignIn);
```

**Swift** (the app's own model): `ProState.signIn: ProSignInInfo?` (`untilMs`, `needed`,
`prompt`, `signingIn`, `refusal`, `devicesInUse`, `codeNeeded`); the commands
`.signInDevice` and `.putOffSignIn`.

**C#** (the app's own model): `ProState.SignIn` (`ProSignIn(UntilMs, Needed, Prompt,
SigningIn, Error, DevicesInUse, CodeNeeded)`, null without an offer);
`new CoreCommand.SignInDevice()` and `new CoreCommand.PutOffSignIn()`.

**Kotlin** (the app's own model): `ProSnapshot.signIn: ProSignIn?` with the same names;
`Command.SignInDevice` and `Command.PutOffSignIn`.

**The web**: `pro.snapshot.sign_in` (`ProSignIn`, as the core's), `await pro.signIn()` and
`pro.putOffSignIn()` in `lib/state/pro.svelte.ts`. `pro.enter(code)` returns null for a
code that was kept: `pro.snapshot.active` says whether Pro is on.

The models, their mappings and the goldens have all of this already; no app shows it yet.

## Tests

* A stand-in snapshot is enough for the dialog: `sign_in` with `prompt` true (and once each
  with `needed`, `signing_in`, `error: Limit` with `devices_in_use: 3`, `code_needed`).
* What to hold: it shows once and after the guides; Not Now and closing send
  `PutOffSignIn`; it closes when `sign_in` is gone; Settings offers it again; Enter Code
  says "Jellyfesh Pro is on." only while `active`.
* The rules themselves are tested in `core/jf-licence/tests/named_server.rs`,
  `core/jf-core/tests/pro.rs` and `core/jf-web/tests/pro.rs`.

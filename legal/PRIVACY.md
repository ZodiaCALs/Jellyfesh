# Jellyfesh Privacy Policy

**Draft for review by a qualified lawyer before Jellyfesh is sold.** This
text is not legal advice and is not in force. Words in square brackets,
such as [Contact email], are blanks to be filled in.

Last updated: [Effective date]

## 1. In short

* Jellyfesh needs no account, and has no analytics, no advertising and no
  tracking. The apps send nothing about your library or how you use them to
  us. The one thing about you they send us is what the Jellyfesh Pro server
  needs when you use it with a Jellyfesh Pro code or account: your device's
  details and IP address, to keep the code or the account within its device
  limit, and, for an account, the name you chose for it (section 4).
* Your library, playlists, play history, settings and lyrics are kept on
  your device.
* Information leaves your device only when you use something that needs
  it: a source you set up, AI Lyrics in its online mode, a speech model
  download, the update check of copies downloaded from our website, the
  check of a Jellyfesh Pro code or account, or a purchase. Each is
  described below.
* We hold personal information only if you buy a Jellyfesh Pro code from
  us, sign a device in with a code or an account on the Jellyfesh Pro
  server, or write to us.

## 2. Who we are

This policy is made by [Seller legal name] of [Address] ("we", "us"), who
makes Jellyfesh. For the information we hold ourselves (section 7), we are
the data controller. You can reach us at [Contact email].

It covers the Jellyfesh apps for macOS, Windows, Linux and Android,
Jellyfesh Web, the `jf` command-line player, the official plugins and the
Jellyfesh website.

## 3. What stays on your device

Jellyfesh keeps these on your device, and does not send them to us:

* **Your library:** the folders you add, the songs' file locations and
  tags, artwork, playlists, favourites and play history.
* **Settings:** your choices in Settings, the sources and plugins you have
  installed and their settings (such as a server address), the providers
  you have allowed AI Lyrics to send audio to, the address of a proxy you
  enter (its password in your system's keychain), and your Jellyfesh Pro
  code if you enter one (in your system's keychain, with what its last
  check said in the app's data folder and, in versions that use the
  Jellyfesh Pro server, a random ID made for this installation).
* **Your Jellyfesh Pro account,** if you sign in to one: its name and what
  its last check said, and a random secret made for this device, in your
  system's keychain. Its password is not kept.
* **Sign-ins:** tokens, cookies and keys that let a plugin stay signed in
  to a service, and the API key you give AI Lyrics. Jellyfesh keeps these
  in your system's keychain: the Keychain on macOS, Credential Manager on
  Windows, the Secret Service on Linux and storage encrypted with the
  Android Keystore on Android. A plugin's cookies are kept in a file that
  is encrypted with a key held in the keychain. Jellyfesh never stores
  your passwords: where a service signs in with a password, it is
  exchanged once for a token.
* **Lyrics made by AI Lyrics** and the speech models you download.

Uninstalling a source in Jellyfesh deletes its settings and sign-in, and
removing a folder takes its songs out of the library (the files stay where
they are). Removing the Jellyfesh app itself can leave its data folder and
keychain entries on your device, which you can delete. Backups you make of
your device, and Android's own backup if it is turned on, can include
Jellyfesh's data; they are handled by you or your backup provider.

## 4. What leaves your device, and when

**Sources you set up.** Online sources work through plugins. When you use
a source, its plugin contacts the server or service you set up, directly
from your device: for example your own Jellyfin, Navidrome or other
Subsonic server, or QQ Music, Spotify or NetEase Cloud Music with your own
account, key or credentials. The plugin sends what the service needs to do
what you asked: your sign-in, what you search for, browse or play, and, for
Spotify, the commands for the device you control. Each plugin can only
contact the servers its package names. That service's own terms and privacy
policy apply to what it receives. We do not receive any of it.

**Community plugins** are made by others or are unofficial. They contact
the services they name in the same way, within the same limits, but we do
not control what they send. They stay off until you turn on Allow
Unofficial Plugins.

**AI Lyrics, online mode.** Only if you choose the online mode, and only
after you allow it for a provider, AI Lyrics sends the audio of the song
you are making lyrics for (as 16 kHz mono sound, in parts of up to eight
minutes) to the speech recognition provider you chose, such as OpenAI,
Groq or a server you name, with your own API key. The request can also
include hints that help recognition, such as the song's language or the
lyrics you are timing. The provider's terms and privacy policy apply, and
the provider may charge your account. You can stop allowing a provider at
any time in Settings, under Extensions, AI Lyrics, Sending Audio.

**AI Lyrics, on this device.** In this mode, which is the default, the
song's audio does not leave your device. The speech models it uses are
downloaded from Hugging Face (huggingface.co) only when you choose to
download one; Hugging Face receives the request, including your IP
address, as for any download.

**Update check.** Copies of Jellyfesh downloaded from our website or our
releases page ask GitHub (api.github.com) whether a newer version exists,
at most once a day while **Check for Updates Automatically** is on, and
when you choose **Check for Updates**. The request carries nothing that
identifies you beyond what any internet request carries, such as your IP
address. Copies from an app store and Jellyfesh Web do not do this.

**Jellyfesh Pro code check.** If you enter a Jellyfesh Pro code, Jellyfesh
checks it: when you enter it, and each time the app opens while we have
launch checks turned on. Jellyfesh Web does the same when its page loads.
It checks our public list, or, from v0.1.2 and once we have set it up, asks
the Jellyfesh Pro server, which it learns of from that list. Settings ›
Extensions › Jellyfesh Pro says whether this device is signed in with the
server. Without a code, Jellyfesh does neither.

**Jellyfesh Pro accounts.** From v0.2.0, and only once we have set the
Jellyfesh Pro server up, you can sign in with a name and a password instead
of entering a code. You never need an account to use Jellyfesh: it is a
second way to hold Jellyfesh Pro, and has nothing to do with your music, your
sources or your settings. Nothing is sent until you make an account or sign
in to one. What is sent then is described below, with what the server gets for
a code.

**Jellyfesh asks first.** Before you enter a code, Jellyfesh says what
signing in sends. If you entered your code when there was no server, Jellyfesh
goes on checking the list, asks you once whether to sign this device in, and
sends the server nothing until you choose **Sign In This Device**. You have 14
days to do so; after that Jellyfesh Pro pauses until you do. Everything else in
Jellyfesh goes on as before.

**With the Jellyfesh Pro server.** Signing in keeps each code and each
account on no more devices than it allows, and not after its expiry date.
Jellyfesh sends the server:

* for a code: two one-way fingerprints of the code, one of which shows that
  you have the code, but never the code itself;
* for an account: when you sign in, the name you chose and a key that your
  device makes from your password, but never the password itself; after that
  only the account's random ID and a random secret made for this device, and,
  when you change the password or delete the account, that key again (and the
  new password's). If you join a code to the account, the code's two
  fingerprints as well;
* a random ID made for this installation of Jellyfesh;
* your device's platform (such as macOS or Android), its operating system
  and version, and its model (such as "Mac14,2" or "Google Pixel 9");
  Jellyfesh Web sends the system and the browser instead (such as
  "Windows 11" and "Chrome 131");
* the Jellyfesh version.

It never sends the name you gave your device, your name or email address,
or anything about your library. (The name of an account is the one you type:
an email address fits, but we do not ask for one.) The server also receives
your IP address, as for any internet request, and our hosting provider may
tell it the approximate location of that address: the country and the city.
Each check at launch asks the server again. **Remove Code** and **Sign Out**
in Settings tell the server to sign the device out. While we have launch
checks turned off, Jellyfesh sends the server nothing by itself and reads
only our public list, at most once a day.

What you do with an account yourself (signing in, changing its password,
seeing or signing out its devices) asks the server at once, also while
launch checks are off.

What the server keeps, and for how long:

* for each account: its name; a one-way fingerprint of the key made from
  your password, from which nobody can sign in, and whether the password is
  one we made for you; who made the account, whether it has Jellyfesh Pro and
  until when, its device limit, whether we blocked it, and the code joined to
  it, if there is one; when it was made and last used; and our own note about
  it, encrypted so that only we can read it: until you or we delete the
  account. An account without Jellyfesh Pro that nobody has
  used for a year is deleted by itself;
* for each device signed in with a code or an account: the code's
  fingerprints, or the account's ID and a one-way fingerprint of the
  device's secret; the installation's random ID, the platform, system, model
  and Jellyfesh version, when it first signed in and last checked, and
  whether it is signed in or was signed out: until 90 days after its last
  check (counting only time while launch checks are on), or 90 days after it
  was signed out;
* the IP address and approximate location the device last came from: 30
  days;
* a history of each code's and each account's sign-ins, refused sign-ins
  and sign-outs, and of changes to it (that the account was made, with its
  name; a new password, without the password), with the device, the time, and
  the IP address and location: 90 days, the IP address and location 30 days;
* how often each code and each account was used on each day, counted by
  platform, without saying on which device or where: 90 days;
* to slow down guessing: for each wrong password, the time, a one-way
  fingerprint of the name that was tried and the IP address it came from (of
  an IPv6 address only the part that names the network), and for each account
  made, the time and that address: a day.

Once a day, the server deletes what is past its time. It deletes a code's or
an account's records at once when the code or the account is deleted. Copies
from which we could put the server back hold deleted records for up to
[7 days, or the age of our oldest backup] more. The server keeps no other log
of requests.

We use this information only to enforce the device limits and expiry dates
of codes and accounts, to protect accounts against guessing, and to see
which devices use a code or an account and how much, so that we can help
you, for example by signing out a device you lost. We may match a code with
your order (section 5) for the same purpose, and we do not use it for
anything else.

[Keep the one of these four paragraphs that says where your server runs.]

The server runs on Cloudflare Workers, with its records in a Cloudflare D1
database, in our own Cloudflare account. Cloudflare, Inc. processes this
information for us as our service provider, under its terms and data
processing addendum, and may process it in the countries where it
operates. Cloudflare may also keep its own records of requests, such as
for security, under its own privacy policy. [Describe the safeguards for
transfers outside the United Kingdom or the European Economic Area.]

The server runs on a computer of our own in [Country], which also keeps its
records. Requests reach it through Cloudflare Tunnel: Cloudflare, Inc.
passes them on for us as our service provider, and can read them while it
does, under its terms and data processing addendum. It may also keep its own
records of requests, such as for security, under its own privacy policy.
[Describe the safeguards for transfers outside the United Kingdom or the
European Economic Area.]

The server runs on a computer of our own in [Country], which also keeps its
records. Requests reach it through Tailscale Funnel: Tailscale Inc. passes
the encrypted connection on and sees the IP address it comes from, but
cannot read what is in it.

The server runs on a computer of our own in [Country], which also keeps its
records. Requests reach it without another company in between.

To have a device signed out or records deleted sooner:

* **with an account**, use Settings › Extensions › Jellyfesh Pro: **Sign
  Out** for this device, the account's list of devices for another one, and
  **Delete Account** for the account with everything the server keeps about
  it;
* **with a code**, use **Remove Code** on that device;
* or write to [Contact email] with the account's name, or with your order
  number or the last five characters of your code, and the device.

If you forget an account's password, write to us: we can give the account a
new one, which the app then asks you to change. We cannot see or send you the
old one.

**Without the server.** Jellyfesh downloads the public list of valid codes
from GitHub (raw.githubusercontent.com): when you enter a code, each time
the app opens while we have launch checks turned on, and otherwise at most
once a day. The request is an ordinary download of a public file: it sends
no code, no part of a code and no identifier, and the comparison happens on
your device. GitHub receives the request, including your IP address, as
for any download, under GitHub's privacy statement.

**The list.** Our public list holds, for each code, its one-way
fingerprints, the day it was added, and its expiry date and device limit
if it has them, and, encrypted so that only we can read them, our own notes
and the code itself (so that we can send it to you again). It does not
hold your name or email address. The Jellyfesh Pro server reads it too.

**Through a proxy.** If your system has a proxy, or you enter one in
Jellyfesh's settings, the connections described here go through it, except
those to servers on your own network. Whoever runs the proxy can see which
servers you contact and, where a connection is not encrypted, what is sent.

**Links you open.** **Open in** a service, and links in Jellyfesh, open the
service's app or your browser, which then work under their own terms.

## 5. Purchases and Jellyfesh Pro codes

**In an app store.** If you buy Jellyfesh Pro in Apple's App Store, the
Microsoft Store or Google Play, the store handles the purchase and your
payment under its own terms and privacy policy. Jellyfesh asks the store,
on your device, whether you own Jellyfesh Pro. We do not receive your
payment details. The stores give us reports about sales, which do not
identify you by name.

**Jellyfesh Pro codes.** If you buy a code from [Code shop], the shop
processes your payment. We receive [the order details: your name, email
address, country, the product, the price and the order number] to deliver
your code, to help you if you lose it, and to keep the records that tax
law requires. We may note the order with the code in our encrypted notes
(section 4), so that we can find your code again.

A code is 20 random characters. It does not contain your name or email
address. A code may have an expiry date and a device limit (the
[Terms of Sale](TERMS-OF-SALE.md)). Versions that use the Jellyfesh Pro
server sign each device in with it (section 4); other versions check the
public list and do not contact us. If we remove a code (for example after
a refund) or sign a device out, or the code expires, Jellyfesh Pro turns
off on the devices concerned. A code joined to a Jellyfesh Pro account gives
that account Pro for as long as the code works.

## 6. What we do not do

We do not run analytics, crash reporting or advertising in Jellyfesh, we
do not track you across apps or websites, and we do not sell or share
personal information. App stores and operating systems may collect
information under their own policies, such as crash reports and usage
statistics you agreed to share with developers, and give us summaries of
it; we use those only to improve Jellyfesh.

## 7. Information we hold, and why

We hold personal information only in these cases:

* **Code orders** (section 5): to deliver and support your code,
  because it is needed for our contract with you, and to keep accounting
  records, because the law requires it.
* **Jellyfesh Pro accounts, and devices signed in with an account or a
  code** (section 4): to give you the account you asked for, to enforce
  device limits and expiry dates and to help you with your account or your
  code, because it is needed for our contract with you, and in our
  legitimate interest in keeping each of them to the devices it allows and
  in protecting accounts against guessing. [Lawyer: confirm the legal
  bases, and whether the IP address and location need any other.]
* **Messages you send us**, by email or through our issue tracker: to
  answer them, because it is in our legitimate interest to help you, or
  because it is needed for our contract with you. Issues on GitHub are
  public and are also governed by GitHub's privacy statement.

We share this information only with the service providers who help us
provide it ([Code shop], [Email provider], and [Cloudflare or Tailscale]
for the Jellyfesh Pro server), with professional advisers, and with authorities
when the law requires it. [Describe any
transfers outside the United Kingdom or the European Economic Area and
their safeguards.]

We keep order records for [Retention period for orders] and messages for
[Retention period for messages], then delete them. The Jellyfesh Pro
server's records are kept as section 4 says.

## 8. Your rights

Depending on where you live, you may have the right to ask us for a copy of
the personal information we hold about you, to have it corrected or
deleted, to restrict or object to how we use it, and to receive it in a
portable form. You can delete a Jellyfesh Pro account yourself (section 4).
Write to [Contact email]. You may also complain to a data
protection authority, such as [Supervisory authority].

We do not sell or share personal information, as those words are used in
California law, and we do not use sensitive personal information.

The information Jellyfesh keeps on your device is under your control: you
can change or delete it in Jellyfesh, or delete the app and its data.

## 9. Jellyfesh Web

Jellyfesh Web runs in your browser. The website it comes from sends the
app's files and receives nothing back from the app. Jellyfesh Web talks
only to the servers you sign in to, and, if you enter a Jellyfesh Pro code
or sign in to a Jellyfesh Pro account, to the Jellyfesh Pro server or GitHub
for the code list (section 4). It keeps your settings, library and plugins
in your browser's storage, with sign-ins encrypted using a key the browser
keeps, and, for the Jellyfesh Pro server, the random ID made for this
browser; it uses no cookies. Clearing the site's data in your
browser removes all of it. If you host Jellyfesh Web yourself, your own
server's practices apply to it.

## 10. Our website

The Jellyfesh website is hosted on GitHub Pages. It uses no cookies, no
analytics and no third-party scripts or fonts. It remembers the language
you choose in your browser's local storage. GitHub, which hosts the site,
may log requests, including IP addresses, under GitHub's privacy statement.

## 11. Security

Connections to online services use HTTPS. A server you add yourself is
reached at the address you give: if that address starts with `http://`,
the connection is not encrypted. Plugins run in a sandbox that limits what
they can do and which servers they can contact. Sign-ins are kept in your
system's keychain. No system is perfectly secure; keep your devices up to
date.

## 12. Children

Jellyfesh is not directed at children under [Minimum age], and we do not
knowingly collect personal information from them.

## 13. Changes to this policy

When Jellyfesh changes what information leaves your device, we will update
this policy before the change is released and say what changed in the
release notes.

## 14. Contact

[Seller legal name], [Address]. Email: [Contact email].

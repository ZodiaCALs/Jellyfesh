# Changelog: AI Lyrics plugin

## 0.0.8 (Jellyfesh v0.2.0, 2027-01-02)

* **Ten speech models to choose from**, from Tiny (78 MB) to Large (3.1 GB),
  where there were four. The list of on-device models is where one is chosen
  now, and it says which one suits the device; the Model setting has left the
  form and keeps what was chosen. Large Turbo is called Large Turbo Compact, as
  there is a Large Turbo at full precision now.
* **In your language.** Plugin API 1.8 (the package needs Jellyfesh v0.2.0):
  the sign-in with an API key and what the plugin says when something fails are
  in Japanese, Simplified and Traditional Chinese beside English.

## 0.0.7 — 2026-11-18

* First release, with Jellyfesh v0.0.7 (plugin API 1.2, a Jellyfesh Pro
  capability): word-timed lyrics made with Whisper on the device (Tiny,
  Base, Small or Large Turbo) or online with your own API key (OpenAI,
  Groq, or a Custom server that speaks OpenAI's speech-to-text API), after
  you allow sending the song's audio. Plain lyrics are timed to the
  recognised words; without them, lines are made from what was recognised.
  Enhanced LRC with a time for every word. Settings in English, Chinese
  (Simplified and Traditional) and Japanese. The online providers were not
  contacted from tests, only a mock server built from their documentation.

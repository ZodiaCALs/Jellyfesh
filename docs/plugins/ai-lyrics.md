# AI Lyrics

The AI Lyrics plugin makes lyrics that follow the song word by word. For a
song without lyrics it listens to the singing and writes down every word
with its time; for a song that has only plain lyrics (no times) it times
those lyrics to the music. It comes with every Jellyfesh app from v0.0.7
and updates with it; the same plugin is also published as a separate
download (`org.jellyfesh.ai-lyrics`, signed with the Jellyfesh release
key). AI Lyrics is part of **Jellyfesh Pro**. How it works inside:
`plugins/ai-lyrics/README.md` and ADR-0019.

## What it is

AI Lyrics uses Whisper, a speech recognition model, either on your device
or at an online service you choose. The result is labelled in the app as
made by AI: recognition makes mistakes, especially with loud music, several
voices or words sung very fast. When the song has plain lyrics, the plugin
keeps their words and only adds the times, so the text stays right even
where the recognition is not.

## Before you start

* **Jellyfesh Pro.** Making lyrics is a Pro feature; without Pro the
  plugin's actions say so.
* **On This Device** (the default) needs a speech model, downloaded once
  when you first ask for one. There are ten, from Tiny (78 MB) to Large
  (3.1 GB): a larger one recognises singing better, and needs more memory
  and time ([Models](#models)). Base is the one to start with.
* **Online** needs an account and an API key at OpenAI or Groq, or the
  address of your own server that speaks OpenAI's speech-to-text API. You
  pay the provider for what you use.

## Set it up

1. In Jellyfesh's settings, open the plugin **AI Lyrics** (among the
   extensions).
2. Choose the **Mode**:
   * **On This Device**: choose a model under **On-Device Models**, below
     the settings. Jellyfesh downloads it, and says which one suits your
     device. Without a choice it is Base, which Jellyfesh offers to download
     the first time you make lyrics.
   * **Online**: choose the **Provider** (OpenAI, Groq or Custom; for Custom
     also the **Server Address**, such as `http://192.168.1.20:8000/v1`),
     then **Sign In** with your API key. Jellyfesh checks the key with one
     request that costs nothing and keeps it in your system's keystore,
     tied to that address.
3. Optionally set the **Language** (Detect, the default, uses the lyrics'
   language when known), and **Create Automatically** to make lyrics for
   every song that starts playing without synced lyrics.

## Settings

| Setting | What it does |
| --- | --- |
| Mode | On This Device or Online |
| Provider (Online) | OpenAI (default), Groq or Custom |
| Server Address (Online) | your server, for Custom |
| Model (Online) | empty for the provider's default: `whisper-1` at OpenAI, `whisper-large-v3-turbo` at Groq |
| Language | Detect, or one of 30 languages |
| Create Automatically | off by default |

The settings are in English, Simplified Chinese, Traditional Chinese and
Japanese.

## Models

**On-Device Models**, below the settings, lists the speech models this
device can run. The round mark is on the one lyrics are made with. Choose
another and Jellyfesh downloads it, going on with the old one until it is
there; **Recommended for this device** marks the most exact one that leaves
your computer or phone enough memory and is done with a song in about the
time the song takes. Every model can be deleted again; if it was the one in
use, Jellyfesh goes on with the nearest one you have.

| Model | Download | Memory | |
| --- | --- | --- | --- |
| Tiny | 78 MB | 280 MB | the quickest; misses many words |
| Base | 148 MB | 410 MB | quick, for a phone or an older computer (the first choice) |
| Base English | 148 MB | 410 MB | songs in English only, better at them than Base |
| Small Compact | 190 MB | 650 MB | more exact than Base, light enough for a phone |
| Small | 488 MB | 950 MB | a good balance of speed and exactness |
| Medium Compact | 539 MB | 1.4 GB | more exact than Small, and slower |
| Large Turbo Compact | 574 MB | 1.1 GB | nearly as exact as Large, and quicker |
| Large Turbo | 1.6 GB | 2.2 GB | the same at full precision |
| Large Compact | 1.1 GB | 2.4 GB | nearly as exact as Large, in half the memory; slow |
| Large | 3.1 GB | 4.4 GB | the most exact, and the slowest |

They are OpenAI's Whisper (MIT License) as whisper.cpp publishes them on
Hugging Face, and each file is checked against its published checksum before
it is used. All but Base English understand about a hundred languages. Before
Jellyfesh v0.2.0 there were four; Large Turbo Compact was called Large Turbo.

## Making lyrics

Ask for AI lyrics from the Lyrics pane, a song's menu or Now Playing. The
app shows what is happening (reading the song, sending, recognising, timing
the words) and you can cancel. Online, long songs go in overlapping parts.
The lyrics are kept for the song and show word by word in Now Playing, the
lyrics bar and Desktop Lyrics; you can delete them. Songs from a source whose
terms keep its content out of AI (Spotify) are refused: nothing of theirs is
read or sent.

## Privacy

| Mode | What leaves your device |
| --- | --- |
| On This Device | nothing |
| Online, OpenAI | the song's audio (16 kHz mono) and your key, to `api.openai.com` |
| Online, Groq | the same, to `api.groq.com` |
| Online, Custom | the same, to your Server Address |

Before the first upload to an address, Jellyfesh asks whether you allow
sending your music there ("AI Lyrics will send this song's audio to …");
Settings shows what you allowed, with **Stop Allowing**.
While making lyrics, the plugin can reach only the addresses you allowed.
The providers' own terms and privacy policies apply to what you send them.

## When something goes wrong

| Message | What to do |
| --- | --- |
| Jellyfesh Pro is needed | Get Pro, or turn the feature off. |
| The model is not downloaded | Download it when asked, or choose a smaller one under On-Device Models. |
| The model's download fails or stays at 0 % | The models come from Hugging Face, which some networks and countries block: set a proxy under Settings › Sources › Proxy, or use Online. A download that stopped goes on from where it was. |
| Sign in / the key was refused | Sign in again with a current key from your provider. |
| Not allowed to send audio there | Allow the address when asked, or use On This Device. |
| The service asks to slow down / is unavailable | Wait and try again; your provider's limits apply. |
| The lyrics are wrong in places | Recognition makes mistakes; plain lyrics, if you have them, make the text right. |

The online client was tested against a mock server that follows OpenAI's and
Groq's documentation, not against the live services.

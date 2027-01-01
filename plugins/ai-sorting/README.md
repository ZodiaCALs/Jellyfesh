# AI Sorting for Jellyfesh

Groups a playlist's songs by language, style or mood from their tags,
titles and lyrics, on the device (ADR-0030); the core groups by singer
itself. The plugin (`org.jellyfesh.ai-sorting`) ships inside every
Jellyfesh app and is part of **Jellyfesh Pro**. It has no network
allowlist: it cannot send anything anywhere.

## How it decides

* **Language** (`src/language.rs`): a language tag or the source's word for
  it; instrumental marks (`zxx`); then the lyrics' scripts: Hangul is Korean,
  kana over 5 % of the Han and kana is Japanese, otherwise Chinese, or
  Cantonese when three distinct written-Cantonese characters show; Latin
  scripts by `whatlang` 0.18.0 with an allowlist, only when it is sure; then
  the title, album and artist. `tests/golden/language.json` holds invented
  cases with whatlang's own answers as the baseline.
* **Style** (`src/style.rs`): genre tags in English, Chinese and Japanese and
  ID3v1 numbers mapped to sixteen styles; other tags stay groups as written;
  songs without a tag get a guess from the text model only when one style
  leads clearly.
* **Mood** (`src/mood.rs`): Calm, Upbeat, Sad, Romantic. The lyrics are cut
  into chunks of whole lines, embedded with the app's text model (the `text`
  import) and averaged; the vector is scored against prototypes made from
  anchor phrases written for this plugin in English, Simplified and
  Traditional Chinese, Japanese and Korean. Unclear, No Lyrics and
  Instrumental take the rest.

Every threshold is in `src/tuning.rs`, and so are each mood's anchor phrases.
They were chosen with Granite Multilingual: another text model needs the
evaluation below run with it, and its own numbers if it does worse with these.
CI's text-model workflow runs `tests/eval/moods.json` (160 passages written for
it: ten per mood in English, Simplified and Traditional Chinese, and Japanese)
and `tests/eval/neutral.json` (40 that say nothing about a mood, to be left
unclear) against the real model and prints each mood's accuracy, as configured
and with the top score alone, by mood and by language (`src/eval.rs`). Started
with `attach` off, it also prints the mood matrix: every passage against every
candidate anchor in `tests/eval/mood-candidates.json`, from which the anchors
were chosen offline. On these invented passages (run 47357712067) the moods
come out right 81.9 % of the time and wrong 3.1 %, the rest unclear: English
90.0 %, Simplified Chinese 85.0 %, Japanese 77.5 %, Traditional Chinese 75.0 %
(its misses mostly unclear, above all in Cantonese). 85 % of the neutral
passages are left unclear: 82.5 % balanced over moods, neutral and languages.
Locally: `JF_TEXT_MODEL=<converted file> cargo test --release -p jf-ai-sorting
--lib -- --ignored --nocapture mood_evaluation`.

To choose the anchors again, save the job log of a run started with `attach`
off and run `python3 tools/tune_moods.py job.log --lead 0.10 --seeds
7,1,2,3,4 --rust` (Python 3 and numpy; no model). It checks that today's
prototypes rebuilt from the matrix score as the run printed, makes the choice
by cross-validation, estimates it on passages that had no say, and prints the
anchors as `src/tuning.rs` constants. The script's opening comment says how to
fetch the log with `gh`.

## Settings

| Setting | Values |
| --- | --- |
| Model | the id of one of the app's text models (`granite-107m-multilingual`). Its format `text-model` (API 1.8) keeps it out of the form: the app's list of models is where it is chosen (`docs/models.md`) |
| Moods | Calm, Upbeat, Sad, Romantic (all on) |
| Use Lyrics | on |
| Guess Missing Styles | on |
| Cantonese | on |

In English, Simplified and Traditional Chinese and Japanese (`l10n/`), as is what
the plugin tells people.

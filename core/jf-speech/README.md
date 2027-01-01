# jf-speech

On-device speech recognition for AI Lyrics (ADR-0019 §5): the Whisper model
catalogue, model downloads and word-timed transcripts.

* `catalogue()` and `model(id)`: the ten models the app offers;
  `recommended(models, device)`: the one that suits a computer or a phone.
* `ModelStore`: downloads a model only when asked, into a folder the app
  chooses (`<data>/speech-models/`). Downloads continue with HTTP ranges,
  can be cancelled (what arrived is kept) and are checked against the
  published SHA-256 (and SHA-1, where there is one) before the model is used.
* `Recognizer` and `recognizer()`: 16 kHz mono audio in, segments with timed
  words out. With the feature `whisper`, `recognizer()` gives whisper.cpp's
  recogniser (through [whisper-rs](https://crates.io/crates/whisper-rs));
  without it, `None` (Jellyfesh Web).

## The feature `whisper`

whisper-rs-sys builds whisper.cpp 1.8.3 from source for the CPU, so a build
with the feature needs:

* CMake and a C and C++ compiler;
* libclang, for bindgen (or `WHISPER_DONT_GENERATE_BINDINGS=1`, which uses
  the bindings whisper-rs-sys ships, generated on Linux x86-64).

whisper-rs-sys passes every `CMAKE_*`, `GGML_*` and `WHISPER_*` environment
variable to that CMake build. Builds that are shipped need `GGML_NATIVE=OFF`:
otherwise ggml is compiled for the build machine's processor (`-march=native`,
or on Windows the instruction sets it finds there) and can crash on the
people's computers. On Windows the static C runtime needs
`CMAKE_POLICY_DEFAULT_CMP0091=NEW` and `CMAKE_MSVC_RUNTIME_LIBRARY=MultiThreaded`,
and an optimised build `CMAKE_C_FLAGS_RELEASE` and `CMAKE_CXX_FLAGS_RELEASE`
set to `-O2 -Ob2 -DNDEBUG` (CI sets them; see `.github/workflows/ci.yml`).
On Android the library needs `libc++_shared.so` next to it
(`cargo ndk --link-libcxx-shared`). ggml does not build for Windows on Arm
with MSVC; it needs clang-cl there.

## Tests

```sh
cargo test -p jf-speech                      # catalogue, downloads, word assembly
cargo test -p jf-speech --features whisper   # also language codes and DTW presets
JF_WHISPER_MODEL=ggml-tiny.bin JF_WHISPER_WAV=speech.wav JF_WHISPER_EXPECT=hello,world \
  cargo test -p jf-speech --features whisper --test whisper_smoke -- --ignored
```

The download tests run against a local HTTP server that serves test data,
not models. The smoke test needs a real model and 16 kHz mono speech; CI's
`speech` job runs it with Tiny and a sentence spoken by espeak-ng.

## Models

The models are OpenAI's [Whisper](https://github.com/openai/whisper) weights,
released by OpenAI under the MIT License, converted to the `ggml` format by
whisper.cpp and published at
`https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-{id}.bin`;
the ones called Compact are whisper.cpp's 5-bit copies. None is part of the
app: a model is downloaded only when the person asks for it, and can be
deleted again.

| Id | Name | Size in bytes | Memory | Work | Languages |
| --- | --- | ---: | ---: | ---: | --- |
| `tiny` | Tiny | 77,691,713 | 280 MB | 20 s | 99 |
| `base` | Base (default) | 147,951,465 | 410 MB | 45 s | 99 |
| `base.en` | Base English | 147.96 million | 410 MB | 45 s | English |
| `small-q5_1` | Small Compact | 190,085,487 | 650 MB | 170 s | 99 |
| `small` | Small | 487,601,967 | 950 MB | 170 s | 99 |
| `medium-q5_0` | Medium Compact | 539,212,467 | 1.4 GB | 550 s | 99 |
| `large-v3-turbo-q5_0` | Large Turbo Compact | 574,041,195 | 1.1 GB | 840 s | 100 |
| `large-v3-turbo` | Large Turbo | 1,624,555,275 | 2.2 GB | 870 s | 100 |
| `large-v3-q5_0` | Large Compact | 1,081,140,203 | 2.4 GB | 1,130 s | 100 |
| `large-v3` | Large | 3,095,033,483 | 4.4 GB | 1,130 s | 100 |

**The sums.** Every download is checked against its SHA-256. For each of the
ten models it was read on 2027-01-01 in three places, which agree on all ten:

1. Arch Linux's packages of these models, `whisper.cpp-model-{id}` in the AUR
   ([mirror](https://github.com/archlinux/aur/tree/whisper.cpp-model-small-q5_1),
   file `PKGBUILD`). The script that writes them downloads each file and
   hashes it
   ([`generate.py`](https://github.com/hrehfeld/archlinux-whisper.cpp-model)).
2. LocalAI's gallery
   ([`gallery/index.yaml`](https://github.com/mudler/LocalAI/blob/master/gallery/index.yaml)),
   whose CI takes each sum from Hugging Face's own record of the file
   (`.github/check_and_update.py`).
3. LocalVocal's list
   ([`data/models/models_directory.json`](https://github.com/locaal-ai/obs-localvocal/blob/master/data/models/models_directory.json)).
   Where it has the sums from is not known.

The first two each get the sum in a way of their own, so neither copies the
other.

| Id | SHA-256 |
| --- | --- |
| `tiny` | `be07e048e1e599ad46341c8d2a135645097a538221678b7acdd1b1919c6e1b21` |
| `base` | `60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe` |
| `base.en` | `a03779c86df3323075f5e796cb2ce5029f00ec8869eee3fdfb897afe36c6d002` |
| `small-q5_1` | `ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb` |
| `small` | `1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b` |
| `medium-q5_0` | `19fea4b380c3a618ec4723c3eef2eb785ffba0d0538cf43f8f235e7b3b34220f` |
| `large-v3-turbo-q5_0` | `394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2` |
| `large-v3-turbo` | `1fc70f774d38eb169993ac391eea357ef47c88757ef72ee5943879b7e8e2bc69` |
| `large-v3-q5_0` | `d75795ecff3f83b5faa89d1900604ad8c780abd5739fae406de19f23ecd98ad1` |
| `large-v3` | `64d182b440b98d5203c4f9bd541544d84c605196c4f7b845dfa11fb23594d1e2` |

Tiny's is also what this project's CI computed from the file itself
(2026-11-18). whisper.cpp's own list
([`models/README.md`](https://github.com/ggml-org/whisper.cpp/blob/master/models/README.md))
has the SHA-1 of eight of them, which are in the catalogue and checked too. It
leaves out its 5-bit Small and Medium, so those two have a SHA-256 alone.

**The sizes** follow from each model's shape (its layers, their widths, its
vocabulary and its 5-bit or 16-bit numbers). Tiny's is the size this project's
CI received. Speech Note's list
([`config/models.json`](https://github.com/mkiol/dsnote/blob/main/config/models.json))
has the same for Large Turbo Compact, and for files of the same shape as Small
Compact and Large Compact. The others fit the rounded sizes whisper.cpp states,
and Base English's is right to a thousandth. They are for the list: a download
goes by the size the server sends.

**Memory and work** were measured on 2027-01-01, without the real files, which
could not be had there. Each model was replaced by a file of its exact shape
with every weight zero. Recognition then does the same calculations in the same
memory, and only the words mean nothing. whisper.cpp 1.8.3 ran as it does in the
app: on the processor with AVX2, the alignment heads of the model (DTW) on,
three threads of a shared server (Intel Xeon, four virtual processors).

* Memory is the most the process ever took, rounded up: loading, a window of 30
  seconds, decoding with the five candidates of a second try, and the words'
  times. whisper.cpp's own README has about 273, 388 and 852 MB, 2.1 and 3.9 GB
  for Tiny, Base, Small, Medium and Large at full size.
* Work is the processor time for a song of four minutes: eleven windows through
  the encoder (eight of the song, three to detect its language) and 700 tokens
  through the decoder, one after the other. It is the least such a song takes,
  since a window that comes out badly is decoded again. The server had other work
  to do as well, so the times are too long rather than too short.

No real song was timed with a real file of the new models, so no app shows a
time. Work only serves `recommended`: the most exact model for every language
that takes at most a third of a computer's memory (a sixth of a phone's) and is
done with those four minutes in four minutes, on up to four threads with one
core left free. A phone's core is taken to do half of what was measured, which is
an assumption. A device is offered what fits into two thirds of its memory (a
third of a phone's).

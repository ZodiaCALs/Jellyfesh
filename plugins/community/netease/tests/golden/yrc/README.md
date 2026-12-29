# YRC golden cases

Invented test data for the conversion of NetEase's word-timed lyrics (YRC)
to enhanced LRC (`src/yrc.rs`) and, with a translation or a romanisation, to
TTML (`src/ttml.rs`); the tests are in `src/yrc_golden.rs`. None of it is from a
real song: the words, times and credits were made up for these tests, with
one exception. `credits_without_time.yrc` starts with the credit line
Jellyfesh v0.1.1 showed raw in place of the lyrics (the owner's report), kept
exactly as NetEase sent it: `{"t":-1,"c":[{"tx":"作曲: "},{"tx":"Alexander Hansen"}]}`,
a composer's credit, not lyrics.

* `<case>.yrc`: the input, in the format NetEase's lyric answers use for
  `yrc.lyric` (a first `#` line says what the case is about).
* `<case>.trans.lrc`, `<case>.roma.lrc`: a translation and a romanisation, as
  NetEase sends them in LRC (optional).
* `<case>.elrc`: the expected enhanced LRC of the words alone.
* `<case>.ttml`: the expected TTML, for a case with a translation or a
  romanisation.

Regenerate the expected files with
`UPDATE_GOLDEN=1 cargo test -p jf-community-netease yrc_golden` and review the
diff.

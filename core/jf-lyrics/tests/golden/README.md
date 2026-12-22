# Golden lyrics

Every input under `lrc/`, `ttml/`, `vtt/` and `plain/` is parsed and compared
with the `.json` beside it (`tests/golden.rs`; `UPDATE_GOLDEN=1 cargo test -p
jf-lyrics --test golden` writes them anew, to review like any change).

The lyrics are invented test data, never a real song's. One exception, in
`lrc/netease_credits.lrc` and `plain/netease_credits.txt`: the credit line
`{"t":-1,"c":[{"tx":"作曲: "},{"tx":"Alexander Hansen"}]}`, a composer credit
as NetEase Cloud Music sent it, which Jellyfesh v0.1.1 showed raw in place of
the lyrics. It is kept exactly as reported; it is a credit, not lyrics.

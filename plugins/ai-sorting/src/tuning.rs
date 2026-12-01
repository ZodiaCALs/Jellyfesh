//! Every threshold the plugin decides with, in one place, so they can be
//! set from the evaluation: `.github/workflows/text-model.yml` runs
//! `tests/eval/moods.json` (passages written for it) against the real text
//! model and prints each mood's accuracy (`src/eval.rs`). These are first
//! values until that output says otherwise.

// ---- Mood ---------------------------------------------------------------------------------------

/// The softmax's temperature over cosine scores: lower is more decisive.
pub const TEMPERATURE: f32 = 0.05;
/// How far over an even share (0.25 for four moods) the top mood must be,
/// from lyrics…
pub const LYRICS_LEAD: f32 = 0.10;
/// …and from a title alone.
pub const TITLE_LEAD: f32 = 0.25;
/// How far the top mood must lead the runner-up.
pub const MARGIN: f32 = 0.05;
/// What a tagged style adds to Upbeat (Metal, Electronic, Hip-Hop, Rock) or
/// Calm (Classical, Easy Listening), in cosine units.
pub const ENERGY: f32 = 0.02;

// ---- Style --------------------------------------------------------------------------------------

/// How far over an even share a guessed style must lead, from lyrics (from
/// a title alone, 0.1 more).
pub const STYLE_LEAD: f32 = 0.20;

// ---- Language -----------------------------------------------------------------------------------

/// Lyrics with fewer weighted letters (a CJK character counts three) say
/// nothing about their language.
pub const MIN_LYRICS: usize = 20;
/// The share of weighted letters that are CJK, from which a text is CJK.
pub const CJK_SHARE: f32 = 0.25;
/// Kana over this share of the Han and kana make a CJK text Japanese
/// (whatlang's own rule).
pub const KANA_SHARE: f32 = 0.05;
/// Distinct written-Cantonese characters that make Chinese lyrics Cantonese.
pub const CANTONESE_MIN: usize = 3;

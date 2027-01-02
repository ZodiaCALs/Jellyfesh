//! What moves, and how (ADR-0056; docs/ui.md, "Movement"). This is the one place
//! that says what each movement is: how far, how long, on which spring or curve,
//! for Lively, for Calm, where only fades are left and where nothing moves. Every
//! view asks it and none has a number of its own. The values are the design's
//! (`jf_tokens::movement`, and `switching` and `motion` for Calm).
//!
//! A movement is a [`Step`]: where something comes from or goes to beside its
//! place, how large it is there, and how it travels and fades. [`Flow`] runs one
//! and can be turned round at any moment, from where it is and with the speed it
//! has. `ui::widgets::motion` draws it. What GTK's stylesheets move (a press, a
//! cover pointed at) is [`css`].

use jf_tokens::{lyrics, motion, movement as lively, player, switching};

use crate::logic::easing::CubicBezier;

pub use jf_tokens::moving::{Level, Movement, Spring};

/// Entering and moving (Misty Fluid).
pub const FLUID: CubicBezier = CubicBezier::new(motion::EASE_FLUID);
/// The opening animation's half disc (Misty Spring).
pub const SPRING: CubicBezier = CubicBezier::new(motion::EASE_SPRING);
/// Leaving (Misty Exit).
pub const EXIT: CubicBezier = CubicBezier::new(motion::EASE_EXIT);

/// How much the app moves for the level the person chose, as the core has it.
pub fn level(animations: jf_core::Animations) -> Level {
    match animations {
        jf_core::Animations::Lively => Level::Lively,
        jf_core::Animations::Calm => Level::Calm,
        jf_core::Animations::Off => Level::Off,
    }
}

// ---- Ways ---------------------------------------------------------------------------------

/// How something gets from where it is to where it belongs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Drive {
    /// At once.
    Jump,
    Spring(Spring),
    Curve {
        ms: u32,
        curve: CubicBezier,
    },
}

impl Drive {
    /// For everything that travels.
    const STANDARD: Drive = Drive::Spring(Spring::STANDARD);
    /// For small things under a pointer.
    const SNAPPY: Drive = Drive::Spring(Spring::SNAPPY);

    const fn fluid(ms: u32) -> Drive {
        Drive::Curve { ms, curve: FLUID }
    }

    const fn exit(ms: u32) -> Drive {
        Drive::Curve { ms, curve: EXIT }
    }

    /// How long until it has come to rest, in ms.
    pub fn ms(self) -> f64 {
        match self {
            Drive::Jump => 0.0,
            Drive::Spring(spring) => f64::from(spring.settles_ms()),
            Drive::Curve { ms, .. } => f64::from(ms),
        }
    }

    /// Where it is `ms` after it set out from 0 towards 1.
    pub fn at(self, ms: f64) -> f64 {
        Way::new(0.0, 1.0, 0.0, self).at(ms)
    }
}

/// One value on its way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Way {
    from: f64,
    to: f64,
    /// Its speed as it sets out, a ms.
    speed: f64,
    drive: Drive,
}

impl Way {
    /// From `from` with `speed` to `to`.
    pub const fn new(from: f64, to: f64, speed: f64, drive: Drive) -> Way {
        Way {
            from,
            to,
            speed,
            drive,
        }
    }

    /// Nowhere to go.
    pub const fn rest(at: f64) -> Way {
        Way::new(at, at, 0.0, Drive::Jump)
    }

    /// Where it goes.
    pub fn end(&self) -> f64 {
        self.to
    }

    /// The spring's swing: what is left of the way at the start, how much of it
    /// comes with the speed, how fast both die and how fast they turn.
    fn swing(&self, spring: Spring) -> (f64, f64, f64, f64) {
        let omega = std::f64::consts::TAU / f64::from(spring.response);
        let zeta = f64::from(spring.damping_ratio()).clamp(0.05, 0.999);
        let damped = omega * (1.0 - zeta * zeta).sqrt();
        let left = self.to - self.from;
        (
            left,
            (zeta * omega * left - self.speed) / damped,
            zeta * omega,
            damped,
        )
    }

    /// Where it is `ms` after it set out.
    pub fn at(&self, ms: f64) -> f64 {
        if ms <= 0.0 && self.drive != Drive::Jump {
            return self.from;
        }
        match self.drive {
            Drive::Jump => self.to,
            Drive::Curve { ms: whole, curve } => {
                self.from + (self.to - self.from) * curve.ease(ms / f64::from(whole.max(1)))
            }
            Drive::Spring(spring) => {
                let (a, b, dies, turns) = self.swing(spring);
                let (sin, cos) = (turns * ms).sin_cos();
                self.to - (-dies * ms).exp() * (a * cos + b * sin)
            }
        }
    }

    /// How fast it goes then, a ms.
    pub fn speed_at(&self, ms: f64) -> f64 {
        if ms <= 0.0 {
            return self.speed;
        }
        match self.drive {
            Drive::Jump => 0.0,
            Drive::Curve { .. } => self.at(ms + 0.5) - self.at((ms - 0.5).max(0.01)),
            Drive::Spring(spring) => {
                let (a, b, dies, turns) = self.swing(spring);
                let (sin, cos) = (turns * ms).sin_cos();
                (-dies * ms).exp() * ((dies * a - turns * b) * cos + (dies * b + turns * a) * sin)
            }
        }
    }

    /// Whether it is there, as far as anyone can see.
    pub fn over(&self, ms: f64) -> bool {
        match self.drive {
            Drive::Jump => true,
            Drive::Curve { ms: whole, .. } => ms >= f64::from(whole),
            // A thousandth of the way, as the design counts it.
            Drive::Spring(spring) => (-self.swing(spring).2 * ms).exp() <= 0.001,
        }
    }
}

/// What something looks like on its way: how far from its place, its size and
/// how much of it shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
    pub opacity: f64,
}

impl Look {
    /// In its place.
    pub const REST: Look = Look {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
        opacity: 1.0,
    };

    pub fn is_rest(&self) -> bool {
        *self == Look::REST
    }
}

/// How something comes or goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    /// It waits this long first, in ms.
    pub delay: f64,
    /// Where it comes from, or goes to, beside its place, in px.
    pub x: f64,
    pub y: f64,
    /// And its size there.
    pub scale: f64,
    pub travel: Drive,
    pub fade: Drive,
}

impl Step {
    /// It is there, or gone, at once.
    pub const AT_ONCE: Step = Step {
        delay: 0.0,
        x: 0.0,
        y: 0.0,
        scale: 1.0,
        travel: Drive::Jump,
        fade: Drive::Jump,
    };

    /// It fades in its place.
    pub const fn fade(fade: Drive) -> Step {
        Step {
            fade,
            ..Step::AT_ONCE
        }
    }

    /// Comes on the standard spring as Lively's things do.
    const fn springing() -> Step {
        Step {
            travel: Drive::STANDARD,
            fade: Drive::fluid(lively::FADE_MS),
            ..Step::AT_ONCE
        }
    }

    /// Travels and fades over `ms` as Calm's things do.
    const fn gliding(ms: u32) -> Step {
        Step {
            travel: Drive::fluid(ms),
            fade: Drive::fluid(ms),
            ..Step::AT_ONCE
        }
    }

    const fn up_by(self, y: f64) -> Step {
        Step { y, ..self }
    }

    const fn aside_by(self, x: f64) -> Step {
        Step { x, ..self }
    }

    const fn grown_from(self, scale: f64) -> Step {
        Step { scale, ..self }
    }

    /// The same, `delay` ms later.
    pub const fn after(self, delay: f64) -> Step {
        Step {
            delay: self.delay + delay,
            ..self
        }
    }

    /// Whether it shows its end at once.
    pub fn is_at_once(&self) -> bool {
        self.travel == Drive::Jump && self.fade == Drive::Jump
    }

    /// How long until it has come to rest, in ms.
    pub fn ms(&self) -> f64 {
        self.delay + self.travel.ms().max(self.fade.ms())
    }

    /// What something coming so looks like `ms` after the start.
    pub fn coming(&self, ms: f64) -> Look {
        let ms = ms - self.delay;
        let left = 1.0 - self.travel.at(ms);
        Look {
            x: self.x * left,
            y: self.y * left,
            scale: 1.0 + (self.scale - 1.0) * left,
            opacity: self.fade.at(ms).clamp(0.0, 1.0),
        }
    }
}

/// Something that takes another's place: how it comes, and how the other goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Change {
    pub coming: Step,
    pub going: Step,
}

impl Change {
    pub const AT_ONCE: Change = Change {
        coming: Step::AT_ONCE,
        going: Step::AT_ONCE,
    };
}

/// Something coming or going, which can be turned round midway.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flow {
    x: Way,
    y: Way,
    scale: Way,
    opacity: Way,
    delay: f64,
    /// Since the last time it was sent somewhere.
    ms: f64,
}

impl Flow {
    /// At rest in `look`.
    pub const fn at(look: Look) -> Flow {
        Flow {
            x: Way::rest(look.x),
            y: Way::rest(look.y),
            scale: Way::rest(look.scale),
            opacity: Way::rest(look.opacity),
            delay: 0.0,
            ms: 0.0,
        }
    }

    /// Coming as `step` says, from its far end.
    pub fn coming(step: Step) -> Flow {
        let mut flow = Flow::at(Look {
            x: step.x,
            y: step.y,
            scale: step.scale,
            opacity: 0.0,
        });
        flow.come(step);
        flow
    }

    fn send(&mut self, to: Look, step: Step) {
        let now = self.look();
        let t = (self.ms - self.delay).max(0.0);
        let on = |way: &Way, now: f64, to: f64, drive: Drive| Way::new(now, to, way.speed_at(t), drive);
        *self = Flow {
            x: on(&self.x, now.x, to.x, step.travel),
            y: on(&self.y, now.y, to.y, step.travel),
            scale: on(&self.scale, now.scale, to.scale, step.travel),
            opacity: on(&self.opacity, now.opacity, to.opacity, step.fade),
            delay: step.delay,
            ms: 0.0,
        };
    }

    /// Sends it to its place, from where it is.
    pub fn come(&mut self, step: Step) {
        self.send(Look::REST, step);
    }

    /// Sends it to `to`, where it stays.
    pub fn send_to(&mut self, to: Look, drive: Drive) {
        let step = Step {
            travel: drive,
            ..Step::fade(drive)
        };
        self.send(to, step);
    }

    /// Where it is going, or is.
    pub fn end(&self) -> Look {
        Look {
            x: self.x.end(),
            y: self.y.end(),
            scale: self.scale.end(),
            opacity: self.opacity.end(),
        }
    }

    /// Sends it away, from where it is.
    pub fn go(&mut self, step: Step) {
        self.send(
            Look {
                x: step.x,
                y: step.y,
                scale: step.scale,
                opacity: 0.0,
            },
            step,
        );
    }

    /// `ms` later.
    pub fn advance(&mut self, ms: f64) {
        self.ms += ms;
    }

    pub fn look(&self) -> Look {
        let t = self.ms - self.delay;
        let each = |f: &dyn Fn(&Way) -> f64| Look {
            x: f(&self.x),
            y: f(&self.y),
            scale: f(&self.scale),
            opacity: f(&self.opacity).clamp(0.0, 1.0),
        };
        if t < 0.0 {
            each(&|way| way.from)
        } else if self.over() {
            each(&|way| way.to)
        } else {
            each(&|way| way.at(t))
        }
    }

    /// Whether it has arrived.
    pub fn over(&self) -> bool {
        let t = self.ms - self.delay;
        t >= 0.0 && self.x.over(t) && self.y.over(t) && self.scale.over(t) && self.opacity.over(t)
    }
}

/// A movement's own time. Its first frame may take long (a page laid out for the
/// first time), and a movement whose time ran on meanwhile would jump to its
/// middle: what a slow frame takes beyond a few ordinary ones is not counted, up
/// to a share that nobody waits for.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pace {
    last_us: Option<i64>,
    waited_ms: f64,
}

/// How far the first frame of a movement is: what was asked for shows in the
/// frame after the click, not in the one after that.
const FIRST_MS: f64 = 16.0;
/// The longest step between two frames, and the most that is waited for in all.
const STEP_MS: f64 = 34.0;
const WAIT_MS: f64 = 240.0;

impl Pace {
    /// How many ms later the frame at the clock's `now_us` is than the one before.
    pub fn step(&mut self, now_us: i64) -> f64 {
        let Some(last) = self.last_us.replace(now_us) else {
            return FIRST_MS;
        };
        let took = (now_us - last).max(0) as f64 / 1_000.0;
        let over = (took - STEP_MS).min(WAIT_MS - self.waited_ms).max(0.0);
        self.waited_ms += over;
        took - over
    }
}

// ---- The movements, as docs/ui.md lists them -----------------------------------------------

/// Where something lies from what it takes the place of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Further up, or further left.
    Before,
    /// Further down, or further right.
    After,
}

impl Side {
    /// Where `to` lies from `from`, by their places in a row.
    pub fn of(from: usize, to: usize) -> Side {
        if to < from { Side::Before } else { Side::After }
    }

    fn sign(self) -> f64 {
        match self {
            Side::Before => -1.0,
            Side::After => 1.0,
        }
    }
}

/// A fade where less movement is asked for: of the switch's own length, at most
/// `dur-1` (ADR-0045 §2).
fn short(ms: u32) -> Drive {
    Drive::fluid(ms.min(motion::DUR_1_MS))
}

/// What leaves, in every level that fades: most of it at once, so that the words of
/// two pages are hardly ever over each other.
fn leaving(m: Movement) -> Step {
    match m {
        Movement::None => Step::AT_ONCE,
        _ => Step::fade(Drive::fluid(lively::FADE_OUT_MS)),
    }
}

/// A change with Lively's own two steps, Calm's coming, and Calm's length for the
/// fade that is left where less movement is asked for.
fn change(m: Movement, lively: Change, calm: Step, calm_ms: u32) -> Change {
    match m {
        Movement::Lively => lively,
        Movement::Calm => Change {
            coming: calm,
            going: leaving(m),
        },
        Movement::Fades => Change {
            coming: Step::fade(short(calm_ms)),
            going: leaving(m),
        },
        Movement::None => Change::AT_ONCE,
    }
}

/// How far what comes in its place rises in Calm.
const CALM_RISE: f64 = 8.0;

/// A place chosen in the sidebar, the bar, the rail or the tabs; and a page opened
/// from a row or a name, which lies after the one it was opened from.
pub fn place(m: Movement, side: Side) -> Change {
    change(
        m,
        Change {
            coming: Step::springing().up_by(side.sign() * f64::from(lively::PAGE_RISE)),
            going: leaving(m),
        },
        Step::gliding(switching::PAGE_IN_MS).up_by(CALM_RISE),
        switching::PAGE_IN_MS,
    )
}

/// Back to the page underneath.
pub fn back(m: Movement) -> Change {
    change(
        m,
        Change {
            coming: Step::springing().up_by(-f64::from(lively::PAGE_RISE)),
            going: leaving(m),
        },
        Step::fade(Drive::fluid(switching::PAGE_BACK_MS)),
        switching::PAGE_BACK_MS,
    )
}

/// The mark of what is chosen (the filled capsule of a place, a segment's thumb)
/// gliding from the old to the new.
pub fn mark(m: Movement) -> Drive {
    match m {
        Movement::Lively => Drive::STANDARD,
        Movement::Calm => Drive::fluid(switching::PAGE_IN_MS),
        _ => Drive::Jump,
    }
}

/// A page opened from its cover: the cover grows into the page's own, its words
/// and buttons rise one after another ([`part`]), and the rest fades in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FromCover {
    pub cover: Drive,
    /// Everything else, in its place.
    pub page: Change,
}

/// `None` where such a page comes as a place.
pub fn from_cover(m: Movement) -> Option<FromCover> {
    (m == Movement::Lively).then(|| FromCover {
        cover: Drive::STANDARD,
        page: Change {
            coming: Step::fade(Drive::fluid(lively::FADE_MS)),
            going: leaving(m),
        },
    })
}

/// Part `index` of something whose parts rise one after another in Lively: a page's
/// words and buttons under its cover, Now Playing's names, controls and pane.
pub fn part(index: usize) -> Step {
    Step::springing()
        .up_by(f64::from(lively::STAGE_RISE))
        .after(f64::from(index as u32 * lively::STAGE_STEP_MS))
}

/// A section of a panel (Settings, a pane, a tab of a page, a guide's page), from
/// the side its tab is on.
pub fn section(m: Movement, side: Side) -> Change {
    let shift = side.sign() * f64::from(lively::SECTION_SHIFT);
    change(
        m,
        Change {
            coming: Step::springing().aside_by(shift),
            going: Step {
                x: -shift / 2.0,
                travel: Drive::STANDARD,
                ..leaving(m)
            },
        },
        Step::gliding(switching::PANE_MS).aside_by(side.sign() * f64::from(lively::SECTION_SHIFT_CALM)),
        switching::PANE_MS,
    )
}

/// How many rows or covers of a list come one after another.
pub const FIRST_ROWS: usize = lively::CASCADE_ROWS as usize;

/// Row `index` of a list that shows for the first time; a cover grows a little
/// too. `None`: it comes with its page.
pub fn first_row(m: Movement, index: usize, cover: bool) -> Option<Step> {
    if m != Movement::Lively {
        return None;
    }
    let turn = index.min(FIRST_ROWS - 1) as u32;
    let scale = if cover {
        f64::from(lively::CASCADE_SCALE)
    } else {
        1.0
    };
    Some(
        Step::springing()
            .up_by(f64::from(lively::CASCADE_RISE))
            .grown_from(scale)
            .after(f64::from(turn * lively::CASCADE_STEP_MS)),
    )
}

/// Rows that are added, removed, sorted or moved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rows {
    /// The others to their new places.
    pub glide: Drive,
    pub coming: Step,
    pub going: Step,
}

pub fn rows(m: Movement) -> Rows {
    let (glide, fade) = match m {
        Movement::Lively => (Drive::STANDARD, Drive::fluid(lively::FADE_MS)),
        Movement::Calm => (
            Drive::fluid(switching::PAGE_IN_MS),
            Drive::fluid(switching::PAGE_IN_MS),
        ),
        Movement::Fades => (Drive::Jump, short(switching::PAGE_IN_MS)),
        Movement::None => (Drive::Jump, Drive::Jump),
    };
    let scale = if m.travels() {
        f64::from(lively::CASCADE_SCALE)
    } else {
        1.0
    };
    Rows {
        glide,
        coming: Step {
            scale,
            travel: glide,
            fade,
            ..Step::AT_ONCE
        },
        going: leaving(m),
    }
}

/// A bar over a page that makes way for it, `height` px high (looks being tried): the
/// two go together, the bar from under the edge above it.
pub fn bar(m: Movement, height: f64) -> Change {
    let rows = rows(m);
    let beside = |step: Step| Step {
        y: -height,
        scale: 1.0,
        travel: rows.glide,
        ..step
    };
    Change {
        coming: beside(rows.coming),
        going: beside(rows.going),
    }
}

/// How large a row or a cover is while it is dragged.
pub fn dragged(m: Movement) -> f64 {
    if m.travels() {
        f64::from(lively::DRAG_SCALE)
    } else {
        1.0
    }
}

/// A heart that is given or taken away, a mark that says something is done.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pop {
    /// It goes to `to` of its size first, then springs back: the new shape of a
    /// heart that is given, the old one of a heart that is taken away.
    Springs {
        to: f64,
        out: Drive,
        back: Drive,
    },
    /// The shapes crossfade.
    Crossfade(Drive),
    AtOnce,
}

/// What a heart shrinks to before it goes.
const TAKEN_SCALE: f64 = 0.8;

pub fn pop(m: Movement, given: bool) -> Pop {
    match m {
        Movement::Lively => Pop::Springs {
            to: if given {
                f64::from(lively::POP_SCALE)
            } else {
                TAKEN_SCALE
            },
            out: Drive::fluid(lively::FADE_OUT_MS),
            back: Drive::SNAPPY,
        },
        Movement::Calm | Movement::Fades => Pop::Crossfade(Drive::fluid(motion::DUR_1_MS)),
        Movement::None => Pop::AtOnce,
    }
}

/// How much of the old shape and of the new one shows, and how large both are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shapes {
    pub old: f64,
    pub new: f64,
    pub scale: f64,
}

impl Shapes {
    /// The new one, at rest.
    pub const NEW: Shapes = Shapes {
        old: 0.0,
        new: 1.0,
        scale: 1.0,
    };

    /// The one in the place of the other, `share` of the way: together they are
    /// always as dark as one.
    fn crossfading(share: f64) -> Shapes {
        let share = share.clamp(0.0, 1.0);
        Shapes {
            old: 1.0 - share * share,
            new: 1.0 - (1.0 - share) * (1.0 - share),
            scale: 1.0,
        }
    }
}

impl Pop {
    /// What shows `ms` after a heart was given, or taken away; `None` once it is at
    /// rest.
    pub fn at(self, given: bool, ms: f64) -> Option<Shapes> {
        match self {
            Pop::AtOnce => None,
            Pop::Crossfade(fade) => (ms < fade.ms()).then(|| Shapes::crossfading(fade.at(ms))),
            Pop::Springs { to, out, back } => {
                let since = ms - out.ms();
                if since < 0.0 {
                    let scale = 1.0 + (to - 1.0) * out.at(ms);
                    let new = if given { 1.0 } else { 0.0 };
                    return Some(Shapes {
                        old: 1.0 - new,
                        new,
                        scale,
                    });
                }
                (since < back.ms()).then(|| Shapes {
                    scale: to + (1.0 - to) * back.at(since),
                    ..Shapes::NEW
                })
            }
        }
    }
}

/// What shows `ms` after a shape began to change into another; `None` once it has.
pub fn changing(drive: Drive, ms: f64) -> Option<Shapes> {
    (ms < drive.ms()).then(|| Shapes::crossfading(drive.at(ms)))
}

/// Shapes that change into each other (Play and Pause, a check).
pub fn shape(m: Movement) -> Drive {
    match m {
        Movement::Lively => Drive::SNAPPY,
        Movement::Calm => Drive::fluid(motion::DUR_1_MS),
        _ => Drive::Jump,
    }
}

/// What popups and sheets grow from in Calm, and sheets shrink to in both.
const CALM_POPUP: f64 = 0.96;

/// A menu or a popover, out of the corner at its button.
pub fn popup(m: Movement) -> Change {
    change(
        m,
        Change {
            coming: Step::springing().grown_from(f64::from(lively::SHEET_SCALE)),
            going: leaving(m),
        },
        Step::gliding(switching::POPUP_MS).grown_from(CALM_POPUP),
        switching::POPUP_MS,
    )
}

/// A sheet or a dialog in the middle of the window.
pub fn sheet(m: Movement) -> Change {
    let mut c = change(
        m,
        Change {
            coming: Step::springing()
                .grown_from(f64::from(lively::SHEET_SCALE))
                .up_by(f64::from(lively::SHEET_RISE)),
            going: leaving(m),
        },
        Step::gliding(switching::POPUP_MS).grown_from(CALM_POPUP),
        switching::POPUP_MS,
    );
    if m.travels() {
        c.going.scale = CALM_POPUP;
        c.going.travel = Drive::exit(lively::FADE_OUT_MS);
    }
    c
}

/// A notice, from the edge it stands at: the window's lower one.
pub fn notice(m: Movement) -> Change {
    let mut c = change(
        m,
        Change {
            coming: Step {
                y: f64::from(lively::NOTICE_SHIFT),
                travel: Drive::SNAPPY,
                fade: Drive::fluid(lively::FADE_MS),
                ..Step::AT_ONCE
            },
            going: leaving(m),
        },
        Step::gliding(switching::PAGE_IN_MS).up_by(CALM_RISE),
        switching::PAGE_IN_MS,
    );
    if m.travels() {
        c.going.y = c.coming.y;
        c.going.travel = Drive::exit(lively::FADE_OUT_MS);
    }
    c
}

/// Now Playing opening and closing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stage {
    /// The player's artwork grows into Now Playing's and goes back: `None` where
    /// the whole view comes and goes as one.
    pub artwork: Option<Drive>,
    /// The view: with the artwork its backdrop alone, and its parts rise
    /// ([`part`]).
    pub opening: Step,
    pub closing: Step,
}

/// How far Now Playing rises in Calm, and sinks.
const CALM_STAGE_RISE: f64 = 32.0;
const CALM_STAGE_SINK: f64 = 24.0;

pub fn now_playing(m: Movement) -> Stage {
    match m {
        Movement::Lively => Stage {
            artwork: Some(Drive::STANDARD),
            opening: Step::fade(Drive::fluid(lively::FADE_MS)),
            closing: leaving(m),
        },
        Movement::Calm => Stage {
            artwork: None,
            opening: Step::gliding(switching::NOW_PLAYING_OPEN_MS).up_by(CALM_STAGE_RISE),
            closing: Step {
                y: CALM_STAGE_SINK,
                travel: Drive::exit(switching::NOW_PLAYING_CLOSE_MS),
                fade: Drive::exit(switching::NOW_PLAYING_CLOSE_MS),
                ..Step::AT_ONCE
            },
        },
        Movement::Fades => Stage {
            artwork: None,
            opening: Step::fade(short(switching::NOW_PLAYING_OPEN_MS)),
            closing: Step::fade(short(switching::NOW_PLAYING_CLOSE_MS)),
        },
        Movement::None => Stage {
            artwork: None,
            opening: Step::AT_ONCE,
            closing: Step::AT_ONCE,
        },
    }
}

/// The names change this much after the artwork, and come this far from the side
/// the song is on, as the player bar's cover does.
const NAMES_DELAY_MS: f64 = 30.0;
const NAMES_SHIFT: f64 = 12.0;

/// The next song's artwork: it comes from the side the song is on, and the one
/// before leaves the other way.
pub fn song(m: Movement, side: Side) -> Change {
    let shift = side.sign() * f64::from(lively::SONG_SHIFT);
    let scale = f64::from(lively::SONG_SCALE);
    match m {
        Movement::Lively => Change {
            coming: Step::springing().aside_by(shift).grown_from(scale),
            going: Step {
                x: -shift,
                scale,
                travel: Drive::STANDARD,
                fade: Drive::exit(lively::FADE_MS),
                ..Step::AT_ONCE
            },
        },
        Movement::Calm => crossfade(Drive::fluid(motion::DUR_3_MS)),
        Movement::Fades => crossfade(Drive::fluid(motion::DUR_1_MS)),
        Movement::None => Change::AT_ONCE,
    }
}

/// Its names.
pub fn song_names(m: Movement, side: Side) -> Change {
    match m {
        Movement::Lively => {
            let shift = side.sign() * NAMES_SHIFT;
            Change {
                coming: Step::springing().aside_by(shift).after(NAMES_DELAY_MS),
                going: Step {
                    x: -shift,
                    travel: Drive::STANDARD,
                    ..leaving(m)
                },
            }
        }
        _ => song(m, side),
    }
}

/// Its cover in the player bar, a small one: as its names, but at once.
pub fn song_in_bar(m: Movement, side: Side) -> Change {
    match m {
        Movement::Lively => Change {
            coming: Step::springing().aside_by(side.sign() * NAMES_SHIFT),
            going: song_names(m, side).going,
        },
        _ => song(m, side),
    }
}

fn crossfade(fade: Drive) -> Change {
    Change {
        coming: Step::fade(fade),
        going: Step::fade(fade),
    }
}

/// How large the artwork is: whole while music plays, resting while it is paused
/// (`player.artwork-paused-scale`) where things may change their size.
pub fn artwork_scale(playing: bool, m: Movement) -> f64 {
    if playing || !m.travels() {
        1.0
    } else {
        f64::from(player::ARTWORK_PAUSED_SCALE)
    }
}

/// The artwork on its way between the two.
pub fn paused(m: Movement) -> Drive {
    match m {
        Movement::Lively => Drive::STANDARD,
        Movement::Calm => Drive::fluid(motion::DUR_3_MS),
        _ => Drive::Jump,
    }
}

/// The player, when the first song starts and when the queue ends: in Lively from
/// below the window's edge, `hidden` px down.
pub fn player(m: Movement, hidden: f64) -> Change {
    let mut c = change(
        m,
        Change {
            coming: Step::springing().up_by(hidden),
            going: leaving(m),
        },
        Step::gliding(switching::PAGE_IN_MS).up_by(CALM_RISE),
        switching::PAGE_IN_MS,
    );
    if m.travels() {
        c.going.y = c.coming.y;
        c.going.travel = c.coming.travel;
    }
    c
}

/// What a window of its own grows from (the mini player, Desktop Lyrics).
const WINDOW_SCALE: f64 = 0.9;

pub fn window(m: Movement) -> Step {
    match m {
        Movement::Lively => Step::springing().grown_from(WINDOW_SCALE),
        Movement::Calm => Step::fade(Drive::fluid(switching::POPUP_MS)),
        Movement::Fades => Step::fade(short(switching::POPUP_MS)),
        Movement::None => Step::AT_ONCE,
    }
}

/// A number, a bar or a ring running to its new value.
pub fn value(m: Movement) -> Drive {
    if m.travels() {
        Drive::fluid(motion::DUR_2_MS)
    } else {
        Drive::Jump
    }
}

/// What was loading, in the place of its placeholder.
pub fn loaded(m: Movement) -> Drive {
    match loaded_ms(m) {
        0 => Drive::Jump,
        ms => Drive::fluid(ms),
    }
}

/// [`loaded`] in ms, for what the toolkit fades itself.
pub fn loaded_ms(m: Movement) -> u32 {
    match m {
        Movement::None => 0,
        _ => lively::FADE_MS,
    }
}

/// The colours of a new theme, accent or appearance, and Now Playing's backdrop
/// at a new song, in ms.
pub fn colours_ms(m: Movement) -> u32 {
    match m {
        Movement::Lively | Movement::Calm => motion::DUR_4_MS,
        Movement::Fades => motion::DUR_1_MS,
        Movement::None => 0,
    }
}

/// A line slider thickening and its thumb appearing.
pub fn slider(m: Movement) -> Drive {
    match m {
        Movement::None => Drive::Jump,
        _ => Drive::fluid(motion::DUR_1_MS),
    }
}

/// The lyrics gliding to the next line, and how much later each line further down
/// starts, in ms. `None`: they are there at once.
pub fn lyrics_glide(m: Movement) -> Option<(Drive, f64)> {
    match m {
        Movement::Lively => Some((Drive::STANDARD, f64::from(lyrics::STAGGER_MS))),
        Movement::Calm => Some((Drive::fluid(motion::DUR_3_MS), 0.0)),
        _ => None,
    }
}

/// The words of the line being sung (ADR-0059 §3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Words {
    /// How far a word goes up as it begins, as a share of the text's size.
    rise: f64,
    /// It takes its own length for it, but at least this long, in ms.
    least_ms: f64,
    /// How much larger a letter of a long note gets.
    grow: f64,
    /// How much of the note one letter takes for that.
    letter: f64,
}

/// `None`: they only light.
pub fn words(m: Movement) -> Option<Words> {
    (m == Movement::Lively).then_some(Words {
        rise: 0.06,
        least_ms: 300.0,
        grow: 0.08,
        letter: 0.5,
    })
}

impl Words {
    /// How long a word `length` ms long takes to go up.
    pub fn rise_ms(&self, length: f64) -> f64 {
        length.max(self.least_ms)
    }

    /// How far up it is `ms` after it began, as a share of the text's size.
    pub fn risen(&self, ms: f64, length: f64) -> f64 {
        self.rise * FLUID.ease((ms / self.rise_ms(length)).clamp(0.0, 1.0))
    }

    /// The size of letter `letter` of a note of `letters`, `ms` after it began. Each
    /// swells and shrinks again for as long as the others, the first with the note's
    /// beginning, the last with its end.
    pub fn swell(&self, ms: f64, length: f64, letter: usize, letters: usize) -> f64 {
        let (share, step) = match letters {
            0 | 1 => (1.0, 0.0),
            n => (self.letter, (1.0 - self.letter) / (n - 1) as f64),
        };
        if length <= 0.0 {
            return 1.0;
        }
        let at = (ms / length - step * letter as f64) / share;
        let up = (std::f64::consts::PI * at.clamp(0.0, 1.0)).sin();
        1.0 + self.grow * up * up
    }
}

/// Whether the level glyph on the playing row moves: only while playing, and it
/// stands still where less movement is asked for.
pub fn level_moves(playing: bool, m: Movement) -> bool {
    playing && m.travels()
}

/// The progress (0 to 1) of something started `elapsed_ms` ago that waits
/// `delay_ms`, then takes `duration_ms`.
pub fn delayed_progress(elapsed_ms: f64, delay_ms: f64, duration_ms: f64) -> f64 {
    if duration_ms <= 0.0 {
        return if elapsed_ms >= delay_ms { 1.0 } else { 0.0 };
    }
    ((elapsed_ms - delay_ms) / duration_ms).clamp(0.0, 1.0)
}

// ---- The stylesheet's part ------------------------------------------------------------------

/// The quick spring as a CSS transition has it: how long, and a curve that passes
/// its end. GTK's transitions know no springs; this follows it within two
/// hundredths of the way (tested below). It is for transitions only: see
/// [`keyframes`].
const SNAPPY_CSS: (f64, [f32; 4]) = (259.0, [0.278, 0.222, 0.191, 1.354]);

/// In how many steps of even time keyframes go along a spring. Straight from one to
/// the next they are never much further from it than a hundredth of the way.
const SPRING_STEPS: u32 = 32;

/// What is pressed like a button: every pill, circle and capsule, but for what is a
/// row, a line of text or a segment, whose mark moves instead.
const PRESSED: [&str; 11] = [
    "button.text-button:not(.segment):not(.detail-subtitle):not(.menu-row)",
    "button.action-pill",
    "button.icon-button",
    "menubutton.icon-button > button",
    "button.nav-capsule",
    "button.np-back",
    "button.np-play",
    "button.bar-play",
    "button.card-play",
    "button.mini-cover",
    "button.row-play-button",
];

/// What is pressed with the button around it: a swatch's dot, a choice's picture.
const PRESSED_PARTS: [(&str, &str); 2] = [
    ("button.swatch", "colordot"),
    ("button.picture-choice", "preview"),
];

/// What a cover stands in, whose state it takes.
const COVERS: [&str; 3] = [
    ".album-grid > child",
    ".album-flow > flowboxchild",
    ".card-button",
];

/// What is chosen among its neighbours, whose mark glides (`widgets::markbox`),
/// and the part of it that the mark is behind.
const MARKED: [(&str, &str); 4] = [
    ("row.nav-item", ".current"),
    ("button.nav-capsule", ".current"),
    ("button.segment", ":checked"),
    ("button.phone-tab", ".on"),
];
/// A phone's tab has its mark behind the icon alone.
const MARKED_PART: &str = "button.phone-tab.on .tab-pill";

/// While the mark is on its way its box draws it, and the chosen one leaves its
/// own out. Nor does it fade in or out as the two change hands.
fn marks(colour: &str, back: &str) -> String {
    let moving = MARKED.map(|(one, _)| format!(".mark-moves {one}")).join(", ");
    let chosen = MARKED.map(|(one, state)| format!("{one}{state}")).join(", ");
    let without = MARKED
        .map(|(one, state)| format!(".mark-moves {one}{state}"))
        .join(", ");
    format!(
        "{moving}, {chosen} {{ transition: color {colour}, transform {back}; }}\n\
         .mark-moves .tab-pill, {MARKED_PART} {{ transition: none; }}\n\
         {without}, .mark-moves {MARKED_PART} {{ \
         background-color: transparent; background-image: none; box-shadow: none; }}\n"
    )
}

/// A time and a curve, as a CSS transition has them.
fn timing(ms: f64, points: [f32; 4]) -> String {
    let num = |v: f64| crate::logic::tokens_css::num(v);
    let [a, b, c, d] = points.map(|v| num(f64::from(v)));
    format!("{}ms cubic-bezier({a}, {b}, {c}, {d})", num(ms))
}

/// What the stylesheet moves, for a level: a button and a cover held down, a cover
/// pointed at with its play button. A sheet of its own over the others, so that
/// these are the only transitions of what it names. `slow` makes everything take
/// that many times as long, to look at it.
pub fn css(m: Movement, slow: f64) -> String {
    let num = |v: f32| crate::logic::tokens_css::num(f64::from(v));
    let fluid = |ms: u32| timing(f64::from(ms) * slow, motion::EASE_FLUID);
    let colours = format!("background-color {0}, color {0}", fluid(motion::DUR_1_MS));
    let snappy = timing(SNAPPY_CSS.0 * slow, SNAPPY_CSS.1);
    let quick = fluid(motion::DUR_0_MS);
    // To its size under the finger, and back; a cover under the pointer.
    let opening = opening(m, slow);
    let (press, back, lift, grow, rise) = match m {
        Movement::None => return String::new(),
        Movement::Fades => return opening,
        Movement::Lively => (
            num(lively::PRESS_SCALE),
            snappy.clone(),
            num(lively::HOVER_LIFT),
            num(lively::HOVER_SCALE),
            snappy,
        ),
        Movement::Calm => (
            num(lively::PRESS_SCALE_CALM),
            quick.clone(),
            num(lively::HOVER_LIFT_CALM),
            num(1.0),
            fluid(motion::DUR_1_MS),
        ),
    };
    let buttons = |state: &str| PRESSED.map(|b| format!("{b}{state}")).join(",\n");
    let covers = |state: &str, part: &str| COVERS.map(|c| format!("{c}{state} {part}")).join(",\n");
    let mut css = format!(
        "{} {{ transition: {colours}, opacity {}, transform {back}; }}\n\
         {} {{ transform: scale({press}); transition: {colours}, transform {quick}; }}\n\
         .card-cover {{ transition: transform {rise}; }}\n\
         .card-cover.pointed {{ transform: translateY(-{lift}px) scale({grow}); }}\n\
         {} {{ transform: scale({press}); transition: transform {quick}; }}\n",
        buttons(""),
        fluid(motion::DUR_1_MS),
        buttons(":active"),
        covers(":active", ".card-cover"),
    );
    for (button, part) in PRESSED_PARTS {
        css.push_str(&format!(
            "{button} {part} {{ transition: transform {back}; }}\n\
             {button}:active {part} {{ transform: scale({press}); transition: transform {quick}; }}\n"
        ));
    }
    if m == Movement::Lively {
        // Its play button springs in with it.
        css.push_str(&format!(
            "button.card-play {{ transform: scale({}); }}\n\
             button.card-play.pointed,\nbutton.card-play:focus-visible {{ transform: none; }}\n\
             button.card-play:active {{ transform: scale({press}); }}\n",
            crate::logic::tokens_css::num(TAKEN_SCALE),
        ));
    }
    css.push_str(&marks(&fluid(motion::DUR_1_MS), &back));
    css.push_str(&opening);
    css
}

/// The class of what has just opened.
pub const GROWS: &str = "grows";

/// The name of the keyframes in which something shows.
const SHOW: &str = "jf-show";

/// What the toolkit opens by itself: a popover out of the corner at its button, a
/// sheet with the window under it dimming, a notice. `ui::popups` opens them at once
/// and then gives them the class [`GROWS`], under which they move so.
fn opening(m: Movement, slow: f64) -> String {
    if m == Movement::None {
        return String::new();
    }
    let kinds = [
        ("popover.grows > contents", "jf-popup", popup(m).coming),
        (".grows floating-sheet > sheet", "jf-sheet", sheet(m).coming),
        ("toast.grows", "jf-notice", notice(m).coming),
    ];
    let mut css = format!("@keyframes {SHOW} {{ from {{ opacity: 0; }} to {{ opacity: 1; }} }}\n");
    for (what, name, step) in kinds {
        let mut parts: Vec<String> = Vec::new();
        if let Some((steps, timing)) = keyframes(step, slow) {
            css.push_str(&format!("@keyframes {name} {{ {steps} }}\n"));
            parts.push(format!("{name} {timing}"));
        }
        if let Some(timing) = curve_css(step.fade, slow) {
            parts.push(format!("{SHOW} {timing}"));
        }
        css.push_str(&format!("{what} {{ animation: {}; }}\n", parts.join(", ")));
    }
    if let Some(timing) = curve_css(sheet(m).coming.fade, slow) {
        css.push_str(&format!(
            ".grows floating-sheet > dimming {{ animation: {SHOW} {timing}; }}\n"
        ));
    }
    // Its arrow is no part of what grows: it shows with it.
    if let Some(timing) = curve_css(popup(m).coming.fade, slow) {
        css.push_str(&format!(
            "@keyframes jf-arrow {{ from {{ background-color: transparent; border-color: transparent; }} }}\n\
             popover.grows > arrow {{ animation: jf-arrow {timing}; }}\n"
        ));
    }
    for class in CORNERS {
        css.push_str(&format!(
            "popover.{} > contents {{ transform-origin: {}% {}%; }}\n",
            class.name(),
            class.x,
            class.y
        ));
    }
    css
}

/// The keyframes of what travels as `step` says, and how the animation that plays
/// them goes; `None`: it is in its place at once.
///
/// A spring is written out, step by step in even time, and not left to a curve that
/// passes its ends. GTK divides by the distance between the two keyframes which its
/// curve is between. Below 0 and above 1 there is only one, and the distance is 0:
/// what opens in that moment is infinitely large, and the renderer ends the app.
fn keyframes(step: Step, slow: f64) -> Option<(String, String)> {
    let num = crate::logic::tokens_css::num;
    // What it looks like with this share of its way behind it.
    let look = |share: f64| {
        let left = 1.0 - share;
        format!(
            "{{ transform: translate({}px, {}px) scale({}); }}",
            num(step.x * left),
            num(step.y * left),
            num(1.0 + (step.scale - 1.0) * left),
        )
    };
    let Drive::Spring(_) = step.travel else {
        let timing = curve_css(step.travel, slow)?;
        return Some((format!("from {} to {}", look(0.0), look(1.0)), timing));
    };
    let whole = step.travel.ms();
    let steps: Vec<String> = (0..=SPRING_STEPS)
        .map(|k| {
            let time = f64::from(k) / f64::from(SPRING_STEPS);
            // It rests in its place, and not a thousandth beside it.
            let share = if k == SPRING_STEPS {
                1.0
            } else {
                step.travel.at(whole * time)
            };
            format!("{}% {}", num(time * 100.0), look(share))
        })
        .collect();
    Some((steps.join(" "), format!("{}ms linear", num(whole * slow))))
}

/// How a CSS animation goes along a curve; `None`: at once. The design's curves stay
/// between 0 and 1, which [`keyframes`] need.
fn curve_css(drive: Drive, slow: f64) -> Option<String> {
    let points = match drive {
        Drive::Jump => return None,
        Drive::Curve { curve, .. } if curve == EXIT => motion::EASE_EXIT,
        Drive::Curve { .. } | Drive::Spring(_) => motion::EASE_FLUID,
    };
    Some(timing(drive.ms() * slow, points))
}

/// The point of a popover that stays where it is while it grows, in hundredths of
/// its width and height: where its button is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Corner {
    pub x: u8,
    pub y: u8,
}

/// The ones the stylesheet has a class for.
const CORNERS: [Corner; 10] = [
    Corner { x: 0, y: 0 },
    Corner { x: 25, y: 0 },
    Corner { x: 50, y: 0 },
    Corner { x: 75, y: 0 },
    Corner { x: 100, y: 0 },
    Corner { x: 0, y: 100 },
    Corner { x: 25, y: 100 },
    Corner { x: 50, y: 100 },
    Corner { x: 75, y: 100 },
    Corner { x: 100, y: 100 },
];

impl Corner {
    /// For a popover `width` px wide and `height` high whose button's middle is at
    /// (`x`, `y`) from its own corner.
    pub fn at(x: f64, y: f64, width: f64, height: f64) -> Corner {
        let share = |at: f64, of: f64| if of > 0.0 { (at / of).clamp(0.0, 1.0) } else { 0.5 };
        Corner {
            x: (share(x, width) * 4.0).round() as u8 * 25,
            y: if share(y, height) < 0.5 { 0 } else { 100 },
        }
    }

    /// Its class.
    pub fn name(self) -> String {
        format!("corner-{}-{}", self.x, self.y)
    }

    /// Every class there is, to take the last one away.
    pub fn names() -> impl Iterator<Item = String> {
        CORNERS.iter().map(|c| c.name())
    }

    /// As shares of the width and the height.
    pub fn share(self) -> (f64, f64) {
        (f64::from(self.x) / 100.0, f64::from(self.y) / 100.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEVELS: [Movement; 4] = [Movement::Lively, Movement::Calm, Movement::Fades, Movement::None];

    fn contract() -> serde_json::Value {
        let text = include_str!("../../../../tests/contract/movement.json");
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn a_level_comes_to_what_the_contract_says() {
        use jf_core::Animations;
        let contract = contract();
        let rows = contract["allowed"].as_array().unwrap();
        assert_eq!(rows.len(), 24);
        for row in rows {
            let flag = |name: &str| row[name].as_bool().unwrap();
            let chosen = match row["animations"].as_str().unwrap() {
                "lively" => Animations::Lively,
                "calm" => Animations::Calm,
                "off" => Animations::Off,
                other => panic!("{other}"),
            };
            let m = Movement::of(
                level(chosen),
                flag("system_less"),
                flag("system_none"),
                flag("reduce_effects"),
            );
            let wanted = match row["movement"].as_str().unwrap() {
                "lively" => Movement::Lively,
                "calm" => Movement::Calm,
                "fades" => Movement::Fades,
                "none" => Movement::None,
                other => panic!("{other}"),
            };
            assert_eq!(m, wanted, "{row}");
        }
    }

    #[test]
    fn the_springs_go_as_the_contract_says() {
        let contract = contract();
        let springs = contract["springs"].as_array().unwrap();
        assert_eq!(springs.len(), 2);
        for (spring, drive) in springs.iter().zip([Drive::STANDARD, Drive::SNAPPY]) {
            let samples = spring["at"].as_array().unwrap();
            assert!(samples.len() > 10);
            for sample in samples {
                let (ms, at) = (sample[0].as_f64().unwrap(), sample[1].as_f64().unwrap());
                assert!(
                    (drive.at(ms) - at).abs() < 0.002,
                    "{drive:?} at {ms}: {}",
                    drive.at(ms)
                );
            }
        }
    }

    #[test]
    fn the_stylesheets_curve_follows_the_quick_spring() {
        let (whole, points) = SNAPPY_CSS;
        let curve = CubicBezier::new(points);
        for ms in (0..600).step_by(5) {
            let ms = f64::from(ms);
            let (spring, css) = (Drive::SNAPPY.at(ms), curve.ease(ms / whole));
            assert!((spring - css).abs() < 0.02, "at {ms}: {spring} {css}");
        }
    }

    /// The steps of the keyframes `name` in `css`: when, in hundredths of their time,
    /// how far down and how large.
    fn steps_of(css: &str, name: &str) -> Vec<(f64, f64, f64)> {
        let rule = css
            .lines()
            .find(|l| l.starts_with(&format!("@keyframes {name} ")))
            .unwrap();
        let number = |text: &str| text.trim().parse::<f64>().unwrap();
        rule.split("% { transform: translate(")
            .collect::<Vec<_>>()
            .windows(2)
            .map(|pair| {
                let when = number(pair[0].rsplit([' ', '{', '}']).next().unwrap());
                let (place, rest) = pair[1].split_once(") scale(").unwrap();
                let down = place.split_once("px, ").unwrap().1.trim_end_matches("px");
                (when, number(down), number(rest.split_once(')').unwrap().0))
            })
            .collect()
    }

    #[test]
    fn what_opens_goes_along_its_spring() {
        let css = css(Movement::Lively, 1.0);
        for (name, step) in [
            ("jf-popup", popup(Movement::Lively).coming),
            ("jf-sheet", sheet(Movement::Lively).coming),
            ("jf-notice", notice(Movement::Lively).coming),
        ] {
            let steps = steps_of(&css, name);
            assert_eq!(steps.len(), SPRING_STEPS as usize + 1, "{name}");
            // The stylesheet has four decimals.
            let scale = (step.scale * 10_000.0).round() / 10_000.0;
            assert_eq!(steps[0], (0.0, step.y, scale), "{name}");
            assert_eq!(steps[steps.len() - 1], (100.0, 0.0, 1.0), "{name}");
            let whole = step.travel.ms();
            for ms in 0..whole as u32 {
                let (ms, time) = (f64::from(ms), f64::from(ms) / whole * 100.0);
                let after = steps.iter().position(|s| s.0 > time).unwrap();
                let (a, b) = (steps[after - 1], steps[after]);
                let between = (time - a.0) / (b.0 - a.0);
                let left = 1.0 - step.travel.at(ms);
                let down = a.1 + (b.1 - a.1) * between;
                let size = a.2 + (b.2 - a.2) * between;
                // A third of a pixel, and a thousandth of the size.
                assert!((down - step.y * left).abs() < 0.3, "{name} at {ms}: {down}");
                let spring = 1.0 + (step.scale - 1.0) * left;
                assert!((size - spring).abs() < 0.001, "{name} at {ms}: {size} {spring}");
            }
        }
    }

    #[test]
    fn no_animation_leaves_its_keyframes() {
        // GTK divides by 0 there (see `keyframes`), and the app ends.
        for m in LEVELS {
            for slow in [1.0, 10.0] {
                let css = css(m, slow);
                for rule in css.split("animation:").skip(1) {
                    let rule = &rule[..rule.find(';').unwrap()];
                    for curve in rule.split("cubic-bezier(").skip(1) {
                        let points: Vec<f64> = curve[..curve.find(')').unwrap()]
                            .split(", ")
                            .map(|p| p.parse().unwrap())
                            .collect();
                        for way in [points[1], points[3]] {
                            assert!((0.0..=1.0).contains(&way), "{m:?}: {rule}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_way_turned_round_goes_on_from_where_it_is_with_its_speed() {
        for drive in [Drive::STANDARD, Drive::SNAPPY] {
            let out = Way::new(0.0, 100.0, 0.0, drive);
            let (at, speed) = (out.at(90.0), out.speed_at(90.0));
            assert!(at > 20.0 && speed > 0.0);
            // The speed is the place's: a ms further is as far as it says.
            assert!((out.at(90.5) - out.at(89.5) - speed).abs() < 0.01);
            let back = Way::new(at, 0.0, speed, drive);
            assert!((back.at(0.0) - at).abs() < 1e-9);
            // It goes on a little before it comes back, and arrives.
            assert!(back.at(4.0) > at, "{} {at}", back.at(4.0));
            assert!((back.speed_at(0.01) - speed).abs() < speed * 0.05);
            assert!(back.at(600.0).abs() < 0.2);
            assert!(!back.over(100.0) && back.over(1_000.0));
        }
        // A curve turned round starts where it is, too.
        let curve = Way::new(0.0, 1.0, 0.0, Drive::fluid(180));
        let back = Way::new(curve.at(40.0), 0.0, curve.speed_at(40.0), Drive::fluid(180));
        assert_eq!(back.at(0.0), curve.at(40.0));
        assert_eq!(back.at(180.0), 0.0);
    }

    #[test]
    fn a_flow_comes_goes_and_turns_round_without_a_jump() {
        let step = place(Movement::Lively, Side::After).coming;
        let mut flow = Flow::coming(step);
        assert_eq!((flow.look().opacity, flow.look().y), (0.0, 24.0));
        flow.advance(60.0);
        let midway = flow.look();
        assert!(midway.y > 0.0 && midway.y < 24.0 && midway.opacity > 0.3);
        flow.go(section(Movement::Lively, Side::After).going);
        let turned = flow.look();
        assert!((turned.y - midway.y).abs() < 1e-9 && (turned.opacity - midway.opacity).abs() < 1e-9);
        for _ in 0..80 {
            flow.advance(16.0);
        }
        assert!(flow.over());
        assert_eq!(flow.look().opacity, 0.0);
        flow.come(step);
        for _ in 0..80 {
            flow.advance(16.0);
        }
        assert!(flow.over() && flow.look().is_rest());
        // One that waits stands at its far end meanwhile.
        let mut late = Flow::coming(part(2));
        late.advance(79.0);
        assert_eq!((late.look().y, late.look().opacity), (20.0, 0.0));
        assert!(!late.over());
    }

    #[test]
    fn a_slow_first_frame_does_not_swallow_the_movement() {
        let mut pace = Pace::default();
        assert_eq!(pace.step(1_000_000), 16.0);
        assert_eq!(pace.step(1_016_000), 16.0);
        // 150 ms for one frame: counted as two ordinary ones.
        assert_eq!(pace.step(1_166_000), 34.0);
        assert_eq!(pace.step(1_182_000), 16.0);
        // Not for ever: a machine that is always slow still gets there.
        let mut now = 1_182_000;
        let mut counted = 0.0;
        for _ in 0..20 {
            now += 100_000;
            counted += pace.step(now);
        }
        assert!(counted > 1_800.0, "{counted}");
    }

    #[test]
    fn places_come_from_where_they_are() {
        let down = place(Movement::Lively, Side::of(1, 4)).coming;
        let up = place(Movement::Lively, Side::of(4, 1)).coming;
        assert_eq!((down.y, up.y), (24.0, -24.0));
        assert_eq!(down.travel, Drive::STANDARD);
        assert_eq!(down.fade.ms(), 140.0);
        assert_eq!(place(Movement::Lively, Side::After).going.fade.ms(), 90.0);
        // Calm: always from below, 8 px over 180 ms.
        for side in [Side::Before, Side::After] {
            let calm = place(Movement::Calm, side).coming;
            assert_eq!((calm.y, calm.travel.ms(), calm.fade.ms()), (8.0, 180.0, 180.0));
        }
        assert_eq!(back(Movement::Lively).coming.y, -24.0);
        let calm = back(Movement::Calm).coming;
        assert_eq!((calm.y, calm.fade.ms(), calm.travel), (0.0, 120.0, Drive::Jump));
        // Only Lively grows a cover into its page.
        assert!(from_cover(Movement::Lively).is_some());
        assert!(from_cover(Movement::Calm).is_none() && from_cover(Movement::Fades).is_none());
    }

    #[test]
    fn sections_come_from_the_side_of_their_tab() {
        let right = section(Movement::Lively, Side::After);
        assert_eq!((right.coming.x, right.going.x), (32.0, -16.0));
        let left = section(Movement::Lively, Side::Before);
        assert_eq!((left.coming.x, left.going.x), (-32.0, 16.0));
        assert_eq!(right.going.fade.ms(), 90.0);
        let calm = section(Movement::Calm, Side::After).coming;
        assert_eq!((calm.x, calm.fade.ms()), (8.0, 120.0));
        assert_eq!(mark(Movement::Lively), Drive::STANDARD);
        assert_eq!(mark(Movement::Calm).ms(), 180.0);
    }

    #[test]
    fn a_list_comes_row_after_row_the_first_time() {
        let row = |i| first_row(Movement::Lively, i, false).unwrap();
        assert_eq!((row(0).y, row(0).delay, row(0).scale), (16.0, 0.0, 1.0));
        assert_eq!(row(3).delay, 72.0);
        // The rest with the last of the fourteen.
        assert_eq!(row(13).delay, 312.0);
        assert_eq!(row(40).delay, 312.0);
        let cover = first_row(Movement::Lively, 1, true).unwrap();
        assert!((cover.scale - 0.97).abs() < 1e-6);
        for m in [Movement::Calm, Movement::Fades, Movement::None] {
            assert_eq!(first_row(m, 0, true), None);
        }
    }

    #[test]
    fn rows_make_room() {
        let lively = rows(Movement::Lively);
        assert_eq!(lively.glide, Drive::STANDARD);
        assert!((lively.coming.scale - 0.97).abs() < 1e-6);
        assert_eq!(lively.going.fade.ms(), 90.0);
        assert_eq!(rows(Movement::Calm).glide.ms(), 180.0);
        assert!((dragged(Movement::Lively) - 1.03).abs() < 1e-6);
        assert!((dragged(Movement::Calm) - 1.03).abs() < 1e-6);
        assert_eq!(dragged(Movement::Fades), 1.0);
    }

    #[test]
    fn popups_sheets_and_notices() {
        let menu = popup(Movement::Lively);
        assert!((menu.coming.scale - 0.92).abs() < 1e-6);
        assert_eq!(menu.going.fade.ms(), 90.0);
        let calm = popup(Movement::Calm).coming;
        assert_eq!((calm.scale, calm.travel.ms()), (0.96, 180.0));
        let lively = sheet(Movement::Lively);
        assert!((lively.coming.scale - 0.92).abs() < 1e-6);
        assert_eq!((lively.coming.y, lively.going.scale), (16.0, 0.96));
        assert_eq!(lively.going.travel.ms(), 90.0);
        assert_eq!(sheet(Movement::Calm).coming.y, 0.0);
        let lively = notice(Movement::Lively);
        assert_eq!((lively.coming.y, lively.going.y), (24.0, 24.0));
        assert_eq!(lively.coming.travel, Drive::SNAPPY);
        assert_eq!(notice(Movement::Calm).coming.y, 8.0);
    }

    #[test]
    fn now_playing_grows_out_of_the_player() {
        let stage = now_playing(Movement::Lively);
        assert_eq!(stage.artwork, Some(Drive::STANDARD));
        assert_eq!((stage.opening.y, stage.opening.fade.ms()), (0.0, 140.0));
        assert_eq!(stage.closing.fade.ms(), 90.0);
        assert_eq!((part(1).y, part(1).delay), (20.0, 40.0));
        let calm = now_playing(Movement::Calm);
        assert_eq!(calm.artwork, None);
        assert_eq!((calm.opening.y, calm.opening.travel.ms()), (32.0, 240.0));
        assert_eq!((calm.closing.y, calm.closing.travel.ms()), (24.0, 200.0));
        // The player's Misty names carry the same lengths.
        assert_eq!(player::OPEN_NOW_PLAYING, "Deeper 240 ms");
        assert_eq!(player::CLOSE_NOW_PLAYING, "Back 200 ms");
    }

    #[test]
    fn the_next_song_comes_from_its_side() {
        let next = song(Movement::Lively, Side::After);
        assert_eq!((next.coming.x, next.going.x), (72.0, -72.0));
        assert!((next.going.scale - 0.9).abs() < 1e-6);
        let previous = song(Movement::Lively, Side::Before);
        assert_eq!((previous.coming.x, previous.going.x), (-72.0, 72.0));
        let names = song_names(Movement::Lively, Side::After).coming;
        assert_eq!((names.x, names.delay), (12.0, 30.0));
        assert_eq!(song_in_bar(Movement::Lively, Side::Before).coming.x, -12.0);
        for calm in [
            song(Movement::Calm, Side::After),
            song_names(Movement::Calm, Side::After),
            song_in_bar(Movement::Calm, Side::After),
        ] {
            assert_eq!((calm.coming.fade.ms(), calm.going.fade.ms()), (380.0, 380.0));
            assert_eq!(calm.coming.x, 0.0);
        }
    }

    #[test]
    fn hearts_shapes_and_values() {
        assert_eq!(
            pop(Movement::Lively, true),
            Pop::Springs {
                to: f64::from(1.3f32),
                out: Drive::fluid(90),
                back: Drive::SNAPPY
            }
        );
        assert!(matches!(pop(Movement::Lively, false), Pop::Springs { to, .. } if to == 0.8));
        assert_eq!(pop(Movement::Calm, true), Pop::Crossfade(Drive::fluid(160)));
        assert_eq!(pop(Movement::None, true), Pop::AtOnce);
        assert_eq!(shape(Movement::Lively), Drive::SNAPPY);
        assert_eq!(shape(Movement::Calm).ms(), 160.0);
        assert_eq!(value(Movement::Calm).ms(), 240.0);
        assert_eq!(loaded(Movement::Fades).ms(), 140.0);
        assert_eq!((loaded_ms(Movement::Lively), loaded_ms(Movement::None)), (140, 0));
        assert_eq!(colours_ms(Movement::Lively), 600);
        assert_eq!(colours_ms(Movement::Fades), 160);
        assert_eq!(slider(Movement::Fades).ms(), 160.0);
    }

    #[test]
    fn a_heart_grows_and_springs_back() {
        let lively = pop(Movement::Lively, true);
        let at = |ms| lively.at(true, ms).unwrap();
        // The new shape from the first moment, at its largest after the way out.
        assert_eq!((at(0.0).new, at(0.0).old, at(0.0).scale), (1.0, 0.0, 1.0));
        assert!((at(89.9).scale - 1.3).abs() < 0.01);
        assert!(at(200.0).scale < 1.1);
        assert_eq!(lively.at(true, 1_200.0), None);
        // Taken away, the old one shrinks first, then the new one grows back.
        let taken = pop(Movement::Lively, false);
        let at = |ms| taken.at(false, ms).unwrap();
        assert_eq!((at(45.0).old, at(45.0).new), (1.0, 0.0));
        assert_eq!((at(91.0).old, at(91.0).new), (0.0, 1.0));
        assert!((at(91.0).scale - 0.8).abs() < 0.02);
        // In Calm the shapes change places, without a gap between them.
        let calm = pop(Movement::Calm, true);
        for ms in [10.0, 40.0, 80.0, 120.0] {
            let shapes = calm.at(true, ms).unwrap();
            assert!(shapes.old + shapes.new >= 1.0, "{ms}");
            assert_eq!(shapes.scale, 1.0);
        }
        assert_eq!(calm.at(true, 160.0), None);
        assert_eq!(pop(Movement::None, true).at(true, 0.0), None);
        assert_eq!(changing(shape(Movement::Fades), 0.0), None);
        assert!(changing(shape(Movement::Lively), 50.0).is_some());
    }

    #[test]
    fn the_artwork_rests_while_paused() {
        assert_eq!(artwork_scale(true, Movement::Lively), 1.0);
        for m in [Movement::Lively, Movement::Calm] {
            assert!((artwork_scale(false, m) - 0.88).abs() < 1e-6);
        }
        assert_eq!(artwork_scale(false, Movement::Fades), 1.0);
        assert_eq!(paused(Movement::Lively), Drive::STANDARD);
        assert_eq!(paused(Movement::Calm).ms(), 380.0);
        assert!(level_moves(true, Movement::Calm));
        assert!(!level_moves(true, Movement::Fades) && !level_moves(false, Movement::Lively));
    }

    #[test]
    fn the_player_the_windows_and_the_lyrics() {
        let first = player(Movement::Lively, 104.0);
        assert_eq!((first.coming.y, first.going.y), (104.0, 104.0));
        assert_eq!(player(Movement::Calm, 104.0).coming.y, 8.0);
        assert_eq!(window(Movement::Lively).scale, 0.9);
        let calm = window(Movement::Calm);
        assert_eq!((calm.scale, calm.fade.ms()), (1.0, 180.0));
        let (drive, stagger) = lyrics_glide(Movement::Lively).unwrap();
        assert_eq!((drive, stagger), (Drive::STANDARD, 40.0));
        let (drive, stagger) = lyrics_glide(Movement::Calm).unwrap();
        assert_eq!((drive.ms(), stagger), (380.0, 0.0));
        assert_eq!(lyrics_glide(Movement::Fades), None);
    }

    /// Every change of a whole thing, by name.
    fn changes(m: Movement) -> Vec<(&'static str, Change)> {
        let stage = now_playing(m);
        let pair = |coming, going| Change { coming, going };
        vec![
            ("place", place(m, Side::After)),
            ("back", back(m)),
            ("section", section(m, Side::Before)),
            ("popup", popup(m)),
            ("sheet", sheet(m)),
            ("notice", notice(m)),
            ("song", song(m, Side::After)),
            ("names", song_names(m, Side::After)),
            ("bar", song_in_bar(m, Side::After)),
            ("player", player(m, 100.0)),
            ("stage", pair(stage.opening, stage.closing)),
            ("rows", pair(rows(m).coming, rows(m).going)),
            ("window", pair(window(m), Step::AT_ONCE)),
        ]
    }

    #[test]
    fn with_less_movement_things_only_fade_and_shortly() {
        for (name, change) in changes(Movement::Fades) {
            for step in [change.coming, change.going] {
                assert_eq!((step.x, step.y, step.scale), (0.0, 0.0, 1.0), "{name}");
                assert!(step.ms() <= f64::from(motion::DUR_1_MS), "{name}: {}", step.ms());
            }
        }
        for (name, change) in changes(Movement::None) {
            assert!(change.coming.is_at_once() && change.going.is_at_once(), "{name}");
        }
        for m in [Movement::Fades, Movement::None] {
            assert_eq!(mark(m), Drive::Jump);
            assert_eq!(shape(m), Drive::Jump);
            assert_eq!(value(m), Drive::Jump);
            assert_eq!(rows(m).glide, Drive::Jump);
        }
    }

    /// ADR-0056 §4: what comes shows in the frame after the click, has most of its
    /// way behind it after 200 ms and all of it in half a second or a little more,
    /// and is whole before it has settled; what goes is out of the way sooner.
    #[test]
    fn everything_is_quick() {
        for m in [Movement::Lively, Movement::Calm] {
            for (name, Change { coming, going }) in changes(m) {
                let first = coming.coming(coming.delay + 17.0);
                assert!(first.opacity > 0.05, "{m:?} {name}: {}", first.opacity);
                let soon = coming.coming(coming.delay + 200.0);
                let left = soon.x.abs() + soon.y.abs();
                let whole = coming.x.abs() + coming.y.abs();
                assert!(left <= whole * 0.1 + 1e-9, "{m:?} {name}: {left} of {whole}");
                assert!(coming.ms() - coming.delay <= 560.0, "{m:?} {name}");
                if m == Movement::Lively {
                    assert!(coming.fade.ms() <= 140.0, "{name}");
                    assert!(going.fade.ms() <= 140.0, "{name}");
                }
            }
        }
    }

    #[test]
    fn the_stylesheet_of_each_level() {
        let lively = css(Movement::Lively, 1.0);
        assert!(lively.contains("transform: scale(0.95)"), "{lively}");
        assert!(lively.contains("translateY(-4px) scale(1.02)"), "{lively}");
        assert!(
            lively.contains("button.card-play { transform: scale(0.8); }"),
            "{lively}"
        );
        assert!(lively.contains("259ms cubic-bezier(0.278, 0.222, 0.191, 1.354)"));
        let calm = css(Movement::Calm, 1.0);
        assert!(calm.contains("transform: scale(0.98)"), "{calm}");
        assert!(calm.contains("translateY(-2px) scale(1)"), "{calm}");
        assert!(!calm.contains("scale(0.8)"));
        let fades = css(Movement::Fades, 1.0);
        assert!(
            !fades.contains("transform:") && !fades.contains("button"),
            "{fades}"
        );
        assert_eq!(css(Movement::None, 1.0), "");
        assert!(css(Movement::Lively, 10.0).contains("2590ms"));
        // Never a shadow, a blur or a size (ADR-0045 §2).
        for m in LEVELS {
            for wrong in ["box-shadow ", "filter", "min-width", "min-height", "padding"] {
                assert!(!css(m, 1.0).contains(wrong), "{m:?}: {wrong}");
            }
        }
    }

    #[test]
    fn a_mark_on_its_way_is_not_drawn_twice() {
        for m in [Movement::Lively, Movement::Calm] {
            let css = css(m, 1.0);
            for one in [
                ".mark-moves row.nav-item.current",
                ".mark-moves button.nav-capsule.current",
                ".mark-moves button.segment:checked",
                ".mark-moves button.phone-tab.on .tab-pill",
            ] {
                let rule = css.split('}').find(|r| {
                    r.contains(one) && r.contains("background-color: transparent; background-image: none")
                });
                assert!(rule.is_some(), "{one}");
            }
        }
        assert!(!css(Movement::Fades, 1.0).contains("mark-moves"));
    }

    #[test]
    fn what_the_toolkit_opens_grows_as_the_table_says() {
        let lively = css(Movement::Lively, 1.0);
        for part in [
            "@keyframes jf-popup { 0% { transform: translate(0px, 0px) scale(0.92); }",
            "@keyframes jf-sheet { 0% { transform: translate(0px, 16px) scale(0.92); }",
            "@keyframes jf-notice { 0% { transform: translate(0px, 24px) scale(1); }",
            "popover.grows > contents { animation: jf-popup 473ms linear, \
             jf-show 140ms cubic-bezier(0.22, 1, 0.36, 1); }",
            "toast.grows { animation: jf-notice 430ms linear",
            ".grows floating-sheet > dimming { animation: jf-show 140ms",
            "popover.corner-75-100 > contents { transform-origin: 75% 100%; }",
        ] {
            assert!(lively.contains(part), "{part} in {lively}");
        }
        let calm = css(Movement::Calm, 1.0);
        assert!(calm.contains("jf-popup { from { transform: translate(0px, 0px) scale(0.96); }"));
        assert!(calm.contains("popover.grows > contents { animation: jf-popup 180ms"));
        // With less movement they only fade, and shortly.
        let fades = css(Movement::Fades, 1.0);
        assert!(!fades.contains("transform:") && fades.contains("toast.grows { animation: jf-show 160ms"));
    }

    #[test]
    fn a_popover_grows_from_its_button() {
        // Under its button, which is over its right end; above it; beside it.
        assert_eq!(Corner::at(190.0, -4.0, 200.0, 300.0), Corner { x: 100, y: 0 });
        assert_eq!(Corner::at(95.0, 310.0, 200.0, 300.0), Corner { x: 50, y: 100 });
        assert_eq!(Corner::at(-30.0, 10.0, 200.0, 300.0), Corner { x: 0, y: 0 });
        for x in 0..=20 {
            for y in [0.0, 300.0] {
                let corner = Corner::at(f64::from(x) * 10.0, y, 200.0, 300.0);
                assert!(CORNERS.contains(&corner), "{corner:?}");
            }
        }
        assert_eq!(Corner { x: 25, y: 100 }.share(), (0.25, 1.0));
    }

    #[test]
    fn delays_hold_progress_at_zero() {
        assert_eq!(delayed_progress(10.0, 30.0, 380.0), 0.0);
        assert_eq!(delayed_progress(220.0, 30.0, 380.0), 0.5);
        assert_eq!(delayed_progress(1_000.0, 30.0, 380.0), 1.0);
        assert_eq!(delayed_progress(40.0, 30.0, 0.0), 1.0);
        assert_eq!(delayed_progress(20.0, 30.0, 0.0), 0.0);
    }
}

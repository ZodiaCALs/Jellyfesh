//! How the sign-in dialog draws the fields a source asks for
//! (`AuthStep::AskFields`, docs/core-api.md "Signing in"): each field as the
//! plugin describes it (label, kind, secret, required, placeholder, help),
//! as Jellyfesh Web's sign-in sheet does. The core and the plugin check the
//! answers; this only decides the input and when Sign In can be pressed.
//! Also whether a code to type elsewhere has a QR code beside it, and which
//! flow's steps a dialog shows and cancels.

use jf_core::{AuthField, AuthFieldKind, AuthStep, AuthUpdate, Command};

/// Whether `update` is a step of the flow a dialog follows: `plugin`'s flow
/// numbered `flow`, the id of the command that started it (`BeginLogin`,
/// `AddAccount` or `ConnectSource`; docs/core-api.md "Signing in"). The
/// dialog knows that number as soon as it sends the command, so it takes no
/// step of another flow, even before its own first step: not the
/// `cancelled` that ends a login a newer one to the same source replaced,
/// which v0.1.1 showed in the next dialog while that dialog's own steps were
/// left out. `None` (nothing was started) takes no step.
pub fn is_step_of(update: &AuthUpdate, plugin: &str, flow: Option<u64>) -> bool {
    update.plugin == plugin && Some(update.flow) == flow
}

/// What closing a sign-in dialog sends: `CancelLogin` for its flow while the
/// flow is not over, also before its first step came (it would otherwise go
/// on unseen until it timed out); nothing once it is over, or when nothing
/// was started.
pub fn cancel_on_close(plugin: &str, flow: Option<u64>, over: bool) -> Option<Command> {
    let flow = flow.filter(|_| !over)?;
    Some(Command::CancelLogin {
        plugin: plugin.to_owned(),
        flow,
    })
}

/// The input a field gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// One line of text.
    Line(Purpose),
    /// One line, masked (passwords, keys), whatever its kind.
    Secret,
    /// Several lines: a `Cookie:` header pasted from a browser.
    Lines,
}

/// What on-screen keyboards and input methods should offer for a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Text,
    Email,
    Url,
    /// Digits only, such as a one-time code.
    Digits,
}

/// The input for a field: masked when it is secret, several lines for a
/// cookie header, otherwise a line for its kind.
pub fn input_for(field: &AuthField) -> Input {
    if field.secret {
        return Input::Secret;
    }
    match field.kind {
        AuthFieldKind::CookieHeader => Input::Lines,
        AuthFieldKind::Email => Input::Line(Purpose::Email),
        AuthFieldKind::Url => Input::Line(Purpose::Url),
        AuthFieldKind::Number => Input::Line(Purpose::Digits),
        AuthFieldKind::Text => Input::Line(Purpose::Text),
    }
}

/// The page drawn as a QR code beside a code to type elsewhere
/// (`AuthStep::ShowCode`'s `qr`, plugin API 1.5, ADR-0036), when the step
/// has one. The dialog shows it with the words every app shows with it.
pub fn code_qr(step: &AuthStep) -> Option<&str> {
    match step {
        AuthStep::ShowCode { qr: Some(page), .. } if !page.trim().is_empty() => Some(page.trim()),
        _ => None,
    }
}

/// Whether Sign In can be pressed: every required field has something in
/// it (spaces alone do not count). Optional fields may stay empty.
pub fn ready<'a>(fields: impl IntoIterator<Item = (&'a AuthField, &'a str)>) -> bool {
    fields
        .into_iter()
        .all(|(field, value)| !field.required || !value.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    const QQ: &str = "community.unofficial.qqmusic";

    fn update(plugin: &str, flow: u64, step: AuthStep) -> AuthUpdate {
        AuthUpdate {
            plugin: plugin.into(),
            flow,
            step,
        }
    }

    fn qr(data: &str) -> AuthStep {
        AuthStep::ShowQr {
            data: data.into(),
            hint: None,
            expires_at_ms: None,
        }
    }

    fn cancelled() -> AuthStep {
        AuthStep::Failed {
            message: "cancelled".into(),
        }
    }

    #[test]
    fn a_dialog_takes_its_own_flows_steps_only() {
        assert!(is_step_of(&update(QQ, 7, qr("a")), QQ, Some(7)));
        assert!(!is_step_of(&update(QQ, 8, qr("a")), QQ, Some(7)), "another flow");
        assert!(
            !is_step_of(&update("org.example.other", 7, qr("a")), QQ, Some(7)),
            "another source"
        );
        assert!(
            !is_step_of(&update(QQ, 7, qr("a")), QQ, None),
            "nothing started, nothing taken: not the first step that comes"
        );
    }

    /// The dialog that said only "cancelled" (v0.1.1, QQ Music): closed while
    /// the core prepared its first step, a dialog cancelled nothing, so its
    /// flow went on unseen; the next dialog for the source took the first
    /// step it saw, that flow's `cancelled`, and its own QR code never came.
    #[test]
    fn a_dialog_closed_before_its_first_step_cancels_its_flow_and_the_next_one_ignores_it() {
        // Started with command 3, closed with no step yet.
        assert_eq!(
            cancel_on_close(QQ, Some(3), false),
            Some(Command::CancelLogin {
                plugin: QQ.into(),
                flow: 3
            })
        );
        // The next dialog, started with command 5, while the first flow ends.
        let next = Some(5);
        assert!(!is_step_of(&update(QQ, 3, qr("old")), QQ, next));
        assert!(!is_step_of(&update(QQ, 3, cancelled()), QQ, next));
        assert!(is_step_of(&update(QQ, 5, qr("new")), QQ, next));
    }

    #[test]
    fn a_flow_that_is_over_or_never_started_is_not_cancelled() {
        assert_eq!(cancel_on_close(QQ, Some(3), true), None);
        assert_eq!(cancel_on_close(QQ, None, false), None);
    }

    fn code(qr: Option<&str>) -> AuthStep {
        AuthStep::ShowCode {
            code: "482 913".into(),
            hint: "In Jellyfin, open Quick Connect.".into(),
            expires_at_ms: None,
            qr: qr.map(str::to_string),
        }
    }

    #[test]
    fn a_code_has_a_qr_code_only_with_a_page() {
        let page = "http://192.168.1.20:8096/web/#/quickconnect?code=482913";
        assert_eq!(code_qr(&code(Some(page))), Some(page));
        assert_eq!(code_qr(&code(None)), None);
        assert_eq!(code_qr(&code(Some("  "))), None);
        assert_eq!(
            code_qr(&AuthStep::ShowQr {
                data: page.into(),
                hint: None,
                expires_at_ms: None
            }),
            None,
            "a QR step is drawn as one already"
        );
        // A Quick Connect page fits a QR code with room to spare.
        let matrix = qrcode::QrCode::new(page.as_bytes()).unwrap();
        assert!(matrix.width() <= 41, "{}", matrix.width());
    }

    fn field(kind: AuthFieldKind, secret: bool, required: bool) -> AuthField {
        AuthField {
            name: "field".into(),
            label: "Field".into(),
            kind,
            secret,
            required,
            placeholder: None,
            help: None,
        }
    }

    #[test]
    fn the_kind_picks_the_input() {
        assert_eq!(
            input_for(&field(AuthFieldKind::Text, false, true)),
            Input::Line(Purpose::Text)
        );
        assert_eq!(
            input_for(&field(AuthFieldKind::Email, false, true)),
            Input::Line(Purpose::Email)
        );
        assert_eq!(
            input_for(&field(AuthFieldKind::Url, false, true)),
            Input::Line(Purpose::Url)
        );
        assert_eq!(
            input_for(&field(AuthFieldKind::Number, false, true)),
            Input::Line(Purpose::Digits)
        );
        assert_eq!(
            input_for(&field(AuthFieldKind::CookieHeader, false, true)),
            Input::Lines
        );
    }

    #[test]
    fn secrets_are_masked_whatever_their_kind() {
        for kind in [
            AuthFieldKind::Text,
            AuthFieldKind::Number,
            AuthFieldKind::CookieHeader,
        ] {
            assert_eq!(input_for(&field(kind, true, true)), Input::Secret);
        }
    }

    #[test]
    fn sign_in_waits_for_the_required_fields_only() {
        let user = field(AuthFieldKind::Text, false, true);
        let password = field(AuthFieldKind::Text, true, true);
        let code = field(AuthFieldKind::Number, false, false);
        assert!(!ready([(&user, ""), (&password, "secret"), (&code, "")]));
        assert!(!ready([(&user, "   "), (&password, "secret"), (&code, "")]));
        assert!(ready([(&user, "listener"), (&password, "secret"), (&code, "")]));
        assert!(ready([(&user, "listener"), (&password, " x "), (&code, "123")]));
        // Nothing to fill in: nothing to wait for.
        assert!(ready([(&code, "")]));
        assert!(ready(std::iter::empty()));
    }
}

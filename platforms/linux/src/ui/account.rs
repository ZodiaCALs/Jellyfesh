//! Accounts of Jellyfesh Pro (ADR-0057; docs/ui.md, "Accounts", docs/accounts.md): the
//! sheet that signs in, which makes an account too and lists an account's devices when it
//! has as many as it may; Your Account; and the questions before signing out and deleting.
//! `logic::account` decides what shows, the core does the rest.
//!
//! A password is in its field and in the command made from it, nowhere else.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use jf_core::{AccountDevice, AccountError, AccountTask, CodeProblem, Command, ProSnapshot};

use crate::logic::account::{self, CodeField, Device, Ended, Line};
use crate::logic::motion::{self, Side};
use crate::logic::pro::Checked;
use crate::ui::i18n::{ago, tr, trf, trn};
use crate::ui::popups;
use crate::ui::prefs::{self, WrapRow};
use crate::ui::pro::{date, utc_offset_s};
use crate::ui::state::{Change, app, soon, spawn};
use crate::ui::style;
use crate::ui::widgets::buttons::small_pill;
use crate::ui::widgets::flow::Flow;
use crate::ui::widgets::motion::MotionBin;

/// The sheets' width, in px.
const WIDTH: i32 = 440;

// ---- Words -----------------------------------------------------------------------------------

/// The line for the account.
pub fn line_text(line: &Line) -> String {
    match line {
        Line::On {
            name,
            checked: Checked::Today,
        } => trf(
            "Signed in as {name} · Pro is on · checked today",
            &[("name", name)],
        ),
        Line::On {
            name,
            checked: Checked::On(at),
        } => trf(
            "Signed in as {name} · Pro is on · checked {date}",
            &[("name", name), ("date", &date(*at))],
        ),
        Line::NoPro { name } => trf(
            "Signed in as {name}. This account has no Pro yet.",
            &[("name", name)],
        ),
        Line::Checking => tr("Checking your account…"),
        Line::Unchecked { until_ms } => trf(
            "Couldn’t check your account; Pro stays on until {date}.",
            &[("date", &date(*until_ms))],
        ),
        Line::Paused(CodeProblem::Offline) => {
            tr("Pro is paused: connect to the internet so Jellyfesh can check your account.")
        }
        Line::Paused(CodeProblem::Unavailable) => {
            tr("Pro is paused: the Jellyfesh Pro server didn’t answer. Try again later.")
        }
        Line::Paused(CodeProblem::Invalid) => {
            tr("Pro is paused: the server’s answer couldn’t be verified. Update Jellyfesh, then try again.")
        }
        Line::Expired { name, last_ms } => trf(
            "Signed in as {name}. Pro of this account ended on {date}.",
            &[("name", name), ("date", &date(*last_ms))],
        ),
        Line::SignedOut { name } => trf(
            "This device was signed out of {name}, so Pro is off. Sign in again to use it here.",
            &[("name", name)],
        ),
    }
}

/// The line under it while the account's Pro has an end.
pub fn works_until_text(last_ms: i64) -> String {
    trf(
        "Pro of this account works until {date}.",
        &[("date", &date(last_ms))],
    )
}

/// Why something asked of the account was not done.
pub fn error_text(error: AccountError, pro: &ProSnapshot) -> String {
    match error {
        AccountError::Name => {
            tr("This name can’t be used. Use 3 to 64 letters, numbers and . _ - @ +, without spaces.")
        }
        AccountError::Password => tr("Use at least 8 characters for the password."),
        AccountError::Wrong => tr("That name or password isn’t right."),
        AccountError::Taken => tr("This name is taken. Choose another, or sign in if it is yours."),
        AccountError::Closed => tr("New accounts are made by the seller. Ask them for one."),
        AccountError::CodeNeeded => tr("To make an account, enter your Jellyfesh Pro code."),
        AccountError::CodeInvalid => {
            tr("This code can’t be used for an account. Check it, or ask the seller.")
        }
        AccountError::CodeTaken => tr("This code belongs to another account. Sign in to that one."),
        AccountError::Limit => limit_text(pro.account_devices.as_deref().unwrap_or_default()),
        AccountError::Blocked => tr("This account can’t sign in now. Ask the seller."),
        AccountError::TooManyTries => {
            let minutes = account::minutes(pro.account_wait_ms) as u64;
            trn(
                "Too many tries. Try again in a minute.",
                "Too many tries. Try again in {count} minutes.",
                minutes,
            )
            .replace("{count}", &minutes.to_string())
        }
        AccountError::Full => tr("No new accounts can be made right now. Try again later, or enter a code."),
        AccountError::NoServer => tr("Accounts aren’t set up yet. Enter a code instead."),
        AccountError::Offline => tr("Couldn’t sign in: connect to the internet and try again."),
        AccountError::Unavailable => {
            tr("Couldn’t sign in: the Jellyfesh Pro server didn’t answer. Try again later.")
        }
        AccountError::Invalid => tr(
            "Couldn’t sign in: the server’s answer couldn’t be verified. Update Jellyfesh, then try again.",
        ),
    }
}

fn limit_text(devices: &[AccountDevice]) -> String {
    trf(
        "This account is signed in on as many devices as it allows ({count}). Choose one to sign out:",
        &[("count", &devices.len().to_string())],
    )
}

fn now_ms() -> i64 {
    gtk::glib::real_time() / 1_000
}

// ---- Parts -----------------------------------------------------------------------------------

fn paragraph(text: &str) -> gtk::Label {
    gtk::Label::builder().label(text).xalign(0.0).wrap(true).build()
}

/// What went wrong, in the danger colour, over the buttons; hidden until it says
/// something.
fn problem_label() -> gtk::Label {
    let problem = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .visible(false)
        .accessible_role(gtk::AccessibleRole::Alert)
        .build();
    problem.add_css_class("error");
    problem
}

/// What was done, where there is nothing else to see of it; hidden until then.
fn done_label() -> gtk::Label {
    gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .visible(false)
        .accessible_role(gtk::AccessibleRole::Status)
        .build()
}

fn say(label: &gtk::Label, text: Option<String>) {
    label.set_visible(text.is_some());
    label.set_label(&text.unwrap_or_default());
}

/// A field with its name over it and help under it, which may be hidden.
struct Field<W: IsA<gtk::Widget>> {
    root: gtk::Box,
    input: W,
    title: gtk::Label,
    help: gtk::Label,
}

impl<W: IsA<gtk::Widget>> Field<W> {
    fn new(title: &str, input: W, help: &str) -> Field<W> {
        let title = gtk::Label::builder().label(title).xalign(0.0).wrap(true).build();
        title.add_css_class("heading");
        let help = gtk::Label::builder().label(help).xalign(0.0).wrap(true).build();
        help.add_css_class("caption");
        help.add_css_class("dim-label");
        input.upcast_ref::<gtk::Widget>().update_relation(&[
            gtk::accessible::Relation::LabelledBy(&[title.upcast_ref()]),
            gtk::accessible::Relation::DescribedBy(&[help.upcast_ref()]),
        ]);
        let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
        root.append(&title);
        root.append(&input);
        root.append(&help);
        Field {
            root,
            input,
            title,
            help,
        }
    }
}

fn password_entry() -> gtk::PasswordEntry {
    gtk::PasswordEntry::builder()
        .show_peek_icon(true)
        .activates_default(true)
        .build()
}

/// A device's row: what it is, when it was used, and what can be done with it.
fn device_row(device: &Device, button: Option<&gtk::Button>) -> gtk::Widget {
    let used = ago(device.used, device.last_ms);
    let under = match &device.version {
        Some(version) => trf(
            "Jellyfesh {version} · last used {time}",
            &[("version", version), ("time", &used)],
        ),
        None => used,
    };
    let end = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    if device.here {
        let here = gtk::Label::new(Some(&tr("This Device")));
        here.add_css_class("dim-label");
        end.append(&here);
    }
    if let Some(button) = button {
        button.set_valign(gtk::Align::Center);
        end.append(button);
    }
    let row = WrapRow::new(&device.title, &end);
    row.set_subtitle(&under);
    row.row.upcast()
}

/// A sheet with `content`, which scrolls where the window is lower than it.
fn sheet(title: &str, content: &impl IsA<gtk::Widget>) -> (adw::Dialog, adw::ToolbarView) {
    let dialog = adw::Dialog::builder().title(title).content_width(WIDTH).build();
    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .child(content)
        .build();
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&scroller));
    dialog.set_child(Some(&view));
    (dialog, view)
}

// ---- Signing in ------------------------------------------------------------------------------

/// What the sheet that signs in shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    SignIn,
    Make,
    /// The devices of an account that is signed in on as many as it may.
    Devices,
}

impl Form {
    fn name(self) -> &'static str {
        match self {
            Form::SignIn => "sign-in",
            Form::Make => "make",
            Form::Devices => "devices",
        }
    }
}

struct SignIn {
    dialog: adw::Dialog,
    view: adw::ToolbarView,
    bin: MotionBin,
    form: Cell<Form>,
    intro: gtk::Label,
    name: Field<gtk::Entry>,
    password: Field<gtk::PasswordEntry>,
    /// "Your Jellyfesh Pro code belongs to the account from then on. …"
    kept: gtk::Label,
    code: Field<gtk::Entry>,
    devices: gtk::ListBox,
    note: gtk::Label,
    problem: gtk::Label,
    go: gtk::Button,
    others: Flow,
    make: gtk::Button,
    enter_code: gtk::Button,
    back: gtk::Button,
    /// The slice's version as something was sent, until it has ended.
    sent: Cell<Option<u64>>,
    /// Something was sent: until then a server that is not there is nobody's business.
    tried: Cell<bool>,
}

/// Opens the sheet that signs in, with an account's `name` in its field if it is to be
/// that one again.
pub fn sign_in(name: Option<&str>) {
    let sheet = SignIn::new(name.unwrap_or_default());
    // Who makes accounts is found out meanwhile; nothing of the person is sent.
    app().send_quiet(Command::LookForAccounts);
    sheet.show();
    let parent = app().window.borrow().upgrade();
    popups::present(&sheet.dialog, parent.as_ref());
    if name.is_some() {
        sheet.password.input.grab_focus();
    } else {
        sheet.name.input.grab_focus();
    }
}

impl SignIn {
    fn new(name: &str) -> Rc<SignIn> {
        let body = gtk::Box::new(gtk::Orientation::Vertical, 14);
        body.add_css_class("sign-in");
        // Its rows are as Settings' are.
        body.add_css_class("settings-section");
        let intro = paragraph(&tr(
            "Sign in with the account you were given, or make one of your own.",
        ));
        let entry = gtk::Entry::builder()
            .text(name)
            .activates_default(true)
            .input_hints(gtk::InputHints::NO_SPELLCHECK | gtk::InputHints::LOWERCASE)
            .build();
        let name = Field::new(
            &tr("Account Name"),
            entry,
            &tr("3 to 64 letters, numbers and . _ - @ +, without spaces."),
        );
        let password = Field::new(&tr("Password"), password_entry(), &tr("At least 8 characters."));
        let belongs =
            tr("Your Jellyfesh Pro code belongs to the account from then on. Its devices go on as before.");
        let kept = paragraph(&belongs);
        let code = gtk::Entry::builder()
            .placeholder_text("XXXXX-XXXXX-XXXXX-XXXXX")
            .input_hints(gtk::InputHints::NO_SPELLCHECK | gtk::InputHints::UPPERCASE_CHARS)
            .activates_default(true)
            .build();
        let code = Field::new(&tr("Code"), code, &belongs);
        let devices = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .build();
        devices.add_css_class("boxed-list");
        let note = paragraph(&tr(
            "Signing in tells the Jellyfesh Pro server this device’s system and model and the Jellyfesh version. The server sees the IP address and the place it suggests, and keeps them with the times of the first sign-in and the last check. Your password stays on this device: only a key made from it is sent. Nothing about your music is sent.",
        ));
        note.add_css_class("caption");
        note.add_css_class("dim-label");
        let problem = problem_label();
        let go = gtk::Button::builder().build();
        go.add_css_class("suggested-action");
        let others = Flow::new(8);
        let make = gtk::Button::with_label(&tr("Make an Account…"));
        let enter_code = gtk::Button::with_label(&tr("Enter Code Instead…"));
        let back = gtk::Button::with_label(&tr("Back"));
        for button in [&make, &enter_code, &back] {
            others.append(button);
        }
        for part in [
            intro.upcast_ref::<gtk::Widget>(),
            name.root.upcast_ref(),
            password.root.upcast_ref(),
            kept.upcast_ref(),
            code.root.upcast_ref(),
            devices.upcast_ref(),
            note.upcast_ref(),
            problem.upcast_ref(),
            go.upcast_ref(),
            others.upcast_ref(),
        ] {
            body.append(part);
        }
        let bin = MotionBin::new(&body);
        let (dialog, view) = sheet("", &bin);
        dialog.set_default_widget(Some(&go));
        let sheet = Rc::new(SignIn {
            dialog,
            view,
            bin,
            form: Cell::new(Form::SignIn),
            intro,
            name,
            password,
            kept,
            code,
            devices,
            note,
            problem,
            go,
            others,
            make,
            enter_code,
            back,
            sent: Cell::new(None),
            tried: Cell::new(false),
        });
        sheet.wire();
        sheet
    }

    fn wire(self: &Rc<Self>) {
        let with = |f: fn(&Rc<SignIn>)| {
            let weak = Rc::downgrade(self);
            move || {
                if let Some(sheet) = weak.upgrade() {
                    f(&sheet);
                }
            }
        };
        let go = with(SignIn::go);
        self.go.connect_clicked(move |_| go());
        let make = with(|sheet| sheet.turn_to(Form::Make));
        self.make.connect_clicked(move |_| make());
        let back = with(|sheet| sheet.turn_to(Form::SignIn));
        self.back.connect_clicked(move |_| back());
        let code = with(|sheet| {
            sheet.dialog.close();
            crate::ui::pro::enter_code();
        });
        self.enter_code.connect_clicked(move |_| code());
        // What was wrong is being put right.
        for field in [
            self.name.input.upcast_ref::<gtk::Editable>(),
            self.password.input.upcast_ref(),
            self.code.input.upcast_ref(),
        ] {
            let typed = with(|sheet| {
                if sheet.problem.is_visible() {
                    app().send_quiet(Command::ForgetAccountError);
                }
                sheet.show();
            });
            field.connect_changed(move |_| typed());
        }
        let changed = with(SignIn::answered);
        app().listen_for(&self.dialog, move |change| {
            if matches!(change, Change::Pro) {
                changed();
            }
        });
        // The sheet lives as long as its window does.
        let held = RefCell::new(Some(self.clone()));
        self.dialog.connect_closed(move |_| {
            held.take();
            app().send_quiet(Command::ForgetAccountError);
        });
    }

    fn typed(&self) -> (String, String) {
        let name = self.name.input.text().trim().to_owned();
        (name, self.password.input.text().to_string())
    }

    /// Shows what the form has to say now.
    fn show(self: &Rc<Self>) {
        let state = app().pro.borrow().clone();
        let form = self.form.get();
        let field = account::code_field(&state);
        let task = state.account_task;
        let busy = matches!(task, Some(AccountTask::SigningIn | AccountTask::Making));
        self.dialog.set_title(&match form {
            Form::Make => tr("Make an Account"),
            _ => tr("Sign In to Jellyfesh Pro"),
        });
        let fields = form != Form::Devices;
        self.intro.set_visible(form == Form::SignIn);
        self.name.root.set_visible(fields);
        self.password.root.set_visible(fields);
        self.name.help.set_visible(form == Form::Make);
        self.password.help.set_visible(form == Form::Make);
        let code = form == Form::Make && field != CodeField::Kept;
        self.kept.set_visible(form == Form::Make && !code);
        self.code.root.set_visible(code);
        if field == CodeField::Needed {
            self.code.title.set_label(&tr("Code"));
            self.code.help.set_label(&tr(
                "Your Jellyfesh Pro code belongs to the account from then on. Its devices go on as before.",
            ));
        } else {
            self.code.title.set_label(&tr("Code (Optional)"));
            self.code.help.set_label(&tr(
                "Without a code, Pro turns on when the seller gives it to your account.",
            ));
        }
        self.note.set_visible(fields);
        self.devices.set_visible(!fields);

        let (name, password) = self.typed();
        let (label, ready) = match form {
            Form::Make if busy => (tr("Making the Account…"), false),
            Form::Make => {
                let code = self.code.input.text();
                let ready = account::can_make_with(&name, &password, field, &code);
                (tr("Make an Account"), ready)
            }
            _ if busy => (tr("Signing In…"), false),
            _ => (tr("Sign In"), account::can_sign_in(&name, &password)),
        };
        self.go.set_visible(fields);
        self.go.set_label(&label);
        self.go.set_sensitive(ready);
        self.make
            .set_visible(form == Form::SignIn && account::can_make(&state));
        self.enter_code.set_visible(form == Form::SignIn && state.codes);
        self.back.set_visible(form != Form::SignIn);
        for button in [&self.make, &self.enter_code, &self.back] {
            button.set_sensitive(!busy);
        }
        self.others.queue_resize();
        // Too many devices: what there is to do stands over their list, and only there.
        let error = state
            .account_error
            .filter(|e| !busy && self.tried.get() && *e != AccountError::Limit);
        say(&self.problem, error.map(|e| error_text(e, &state)));
        if !fields {
            self.list_devices(&state, busy);
        }
        popups::fit_height(&self.dialog, &self.view, WIDTH);
    }

    /// The devices, one of which has to go for this one.
    fn list_devices(self: &Rc<Self>, state: &ProSnapshot, busy: bool) {
        let Some(all) = state.account_devices.as_deref() else {
            self.devices.set_sensitive(!busy);
            return;
        };
        self.devices.set_sensitive(true);
        self.devices.remove_all();
        self.intro.set_label(&limit_text(all));
        self.intro.set_visible(true);
        for device in account::devices(all, now_ms()) {
            let button = small_pill(&tr("Sign Out and Sign In Here"));
            button.set_sensitive(!busy);
            let weak = Rc::downgrade(self);
            let id = device.id.clone();
            button.connect_clicked(move |_| {
                if let Some(sheet) = weak.upgrade() {
                    sheet.send(Some(id.clone()));
                }
            });
            self.devices.append(&device_row(&device, Some(&button)));
        }
    }

    /// Shows another form, from the side it is on.
    fn turn_to(self: &Rc<Self>, form: Form) {
        let before = self.form.get();
        if before == form {
            return;
        }
        if self.problem.is_visible() {
            app().send_quiet(Command::ForgetAccountError);
        }
        let side = Side::of(before as usize, form as usize);
        let change = motion::section(style::movement(), side);
        self.bin.switch(before.name(), form.name(), change, || {
            self.form.set(form);
            self.show();
        });
        if form != Form::Devices {
            self.name.input.grab_focus();
        }
    }

    fn go(self: &Rc<Self>) {
        if !self.go.is_sensitive() {
            return;
        }
        match self.form.get() {
            Form::SignIn => self.send(None),
            Form::Devices => {}
            Form::Make => {
                let (name, password) = self.typed();
                let field = account::code_field(&app().pro.borrow());
                let code = account::code_to_send(field, &self.code.input.text());
                self.sending();
                app().send_quiet(Command::MakeAccount {
                    name,
                    password: password.into(),
                    code,
                });
            }
        }
    }

    /// Signs in, in place of a device that has to go if there is one.
    fn send(self: &Rc<Self>, instead_of: Option<String>) {
        let (name, password) = self.typed();
        self.sending();
        app().send_quiet(Command::SignInAccount {
            name,
            password: password.into(),
            instead_of,
        });
    }

    fn sending(&self) {
        self.tried.set(true);
        self.sent.set(Some(app().pro.borrow().version));
        self.go.set_sensitive(false);
        self.devices.set_sensitive(false);
    }

    /// The core has said something about Pro.
    fn answered(self: &Rc<Self>) {
        let state = app().pro.borrow().clone();
        let ended = self.sent.get().map(|at| account::ended(&state, at));
        // The account is there, also one that was just made: only this device is not in
        // yet.
        let full = state.account_error == Some(AccountError::Limit) && self.tried.get();
        if full && ended != Some(Ended::Not) && self.form.get() != Form::Devices {
            self.sent.set(None);
            self.turn_to_devices();
            return;
        }
        match ended {
            None | Some(Ended::Not) => self.show(),
            Some(Ended::Done | Ended::SignedOut) => {
                self.sent.set(None);
                self.dialog.close();
                let said = match state.account.as_ref().filter(|_| !state.active) {
                    Some(account) => line_text(&account::line(account, now_ms(), utc_offset_s())),
                    None => tr("Jellyfesh Pro is on."),
                };
                app().toast(&said);
            }
            Some(Ended::Failed(error)) => {
                self.sent.set(None);
                self.show();
                match error {
                    AccountError::Wrong | AccountError::Password => {
                        self.password.input.grab_focus();
                    }
                    AccountError::Name | AccountError::Taken => {
                        self.name.input.grab_focus();
                    }
                    AccountError::CodeNeeded | AccountError::CodeInvalid | AccountError::CodeTaken => {
                        self.code.input.grab_focus();
                    }
                    _ => {}
                }
            }
        }
    }

    fn turn_to_devices(self: &Rc<Self>) {
        let before = self.form.get();
        let change = motion::section(style::movement(), Side::After);
        self.bin.switch(before.name(), Form::Devices.name(), change, || {
            self.form.set(Form::Devices);
            self.show();
        });
    }
}

// ---- Your Account ------------------------------------------------------------------------------

struct Yours {
    dialog: adw::Dialog,
    view: adw::ToolbarView,
    name: gtk::Label,
    line: gtk::Label,
    until: gtk::Label,
    devices: adw::PreferencesGroup,
    devices_title: gtk::Label,
    rows: RefCell<Vec<gtk::Widget>>,
    others: gtk::Button,
    devices_problem: gtk::Label,
    current: adw::PasswordEntryRow,
    new: adw::PasswordEntryRow,
    change: gtk::Button,
    password_problem: gtk::Label,
    password_done: gtk::Label,
    add_code: gtk::Button,
    delete: gtk::Button,
    delete_problem: gtk::Label,
    sent: Cell<Option<(Asked, u64)>>,
}

/// What was asked of the account last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    Devices,
    Password,
    Deletion,
}

/// Opens Your Account, at the password if it is to be changed.
pub fn your_account(at_password: bool) {
    let sheet = Yours::new();
    sheet.send(Asked::Devices, Command::LoadAccountDevices);
    sheet.show();
    let parent = app().window.borrow().upgrade();
    popups::present(&sheet.dialog, parent.as_ref());
    if at_password {
        let current = sheet.current.downgrade();
        soon(move || {
            if let Some(current) = current.upgrade() {
                current.grab_focus();
            }
        });
    }
}

impl Yours {
    fn new() -> Rc<Yours> {
        let body = gtk::Box::new(gtk::Orientation::Vertical, 18);
        body.add_css_class("sign-in");
        // Its rows are as Settings' are.
        body.add_css_class("settings-section");
        let name = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .wrap_mode(gtk::pango::WrapMode::WordChar)
            .accessible_role(gtk::AccessibleRole::Heading)
            .build();
        name.add_css_class("title-2");
        let line = paragraph("");
        let until = paragraph("");
        until.add_css_class("dim-label");
        let head = gtk::Box::new(gtk::Orientation::Vertical, 4);
        for label in [&name, &line, &until] {
            head.append(label);
        }
        let others = small_pill(&tr("Sign Out All Others"));
        others.set_valign(gtk::Align::Center);
        let (devices, devices_title) = prefs::titled_group(&tr("Devices"), &others);
        let devices_problem = problem_label();
        let passwords = adw::PreferencesGroup::builder()
            .title(tr("Change Password"))
            .build();
        let current = adw::PasswordEntryRow::builder()
            .title(tr("Current Password"))
            .build();
        let new = adw::PasswordEntryRow::builder().title(tr("New Password")).build();
        passwords.add(&current);
        passwords.add(&new);
        let password_problem = problem_label();
        // Here, not in a notice: the sheet would be over it.
        let password_done = done_label();
        let change = gtk::Button::with_label(&tr("Change Password"));
        change.set_halign(gtk::Align::End);
        let under = gtk::Box::new(gtk::Orientation::Vertical, 10);
        for set in [
            gtk::prelude::WidgetExt::set_margin_top,
            gtk::prelude::WidgetExt::set_margin_bottom,
            gtk::prelude::WidgetExt::set_margin_start,
            gtk::prelude::WidgetExt::set_margin_end,
        ] {
            set(&under, 12);
        }
        under.append(&password_problem);
        under.append(&password_done);
        under.append(&change);
        passwords.add(&under);
        let add_code = gtk::Button::with_label(&tr("Add a Code…"));
        let delete = gtk::Button::with_label(&tr("Delete Account…"));
        delete.add_css_class("destructive-action");
        let delete_problem = problem_label();
        let last = Flow::new(8);
        last.append(&add_code);
        last.append(&delete);
        for part in [
            head.upcast_ref::<gtk::Widget>(),
            devices.upcast_ref(),
            devices_problem.upcast_ref(),
            passwords.upcast_ref(),
            delete_problem.upcast_ref(),
            last.upcast_ref(),
        ] {
            body.append(part);
        }
        let (dialog, view) = sheet(&tr("Your Account"), &body);
        let sheet = Rc::new(Yours {
            dialog,
            view,
            name,
            line,
            until,
            devices,
            devices_title,
            rows: RefCell::default(),
            others,
            devices_problem,
            current,
            new,
            change,
            password_problem,
            password_done,
            add_code,
            delete,
            delete_problem,
            sent: Cell::new(None),
        });
        sheet.wire();
        sheet
    }

    fn wire(self: &Rc<Self>) {
        let with = |f: fn(&Rc<Yours>)| {
            let weak = Rc::downgrade(self);
            move || {
                if let Some(sheet) = weak.upgrade() {
                    f(&sheet);
                }
            }
        };
        let others = with(|sheet| {
            sheet.send(Asked::Devices, Command::SignOutAccountDevices { device: None });
        });
        self.others.connect_clicked(move |_| others());
        let change = with(Yours::change_password);
        self.change.connect_clicked(move |_| change());
        for field in [&self.current, &self.new] {
            let typed = with(|sheet| {
                say(&sheet.password_problem, None);
                say(&sheet.password_done, None);
                sheet.show();
            });
            field.connect_changed(move |_| typed());
            let done = with(Yours::change_password);
            field.connect_entry_activated(move |_| done());
        }
        let code = with(|sheet| {
            sheet.dialog.close();
            crate::ui::pro::enter_code();
        });
        self.add_code.connect_clicked(move |_| code());
        let delete = with(|sheet| {
            let sheet = sheet.clone();
            spawn(async move { sheet.ask_to_delete().await });
        });
        self.delete.connect_clicked(move |_| delete());
        let changed = with(Yours::answered);
        app().listen_for(&self.dialog, move |change| {
            if matches!(change, Change::Pro) {
                changed();
            }
        });
        let held = RefCell::new(Some(self.clone()));
        self.dialog.connect_closed(move |_| {
            held.take();
            app().send_quiet(Command::ForgetAccountError);
        });
    }

    fn send(&self, asked: Asked, command: Command) {
        self.sent.set(Some((asked, app().pro.borrow().version)));
        for problem in [
            &self.devices_problem,
            &self.password_problem,
            &self.password_done,
            &self.delete_problem,
        ] {
            say(problem, None);
        }
        app().send_quiet(command);
    }

    fn change_password(self: &Rc<Self>) {
        if !self.change.is_sensitive() {
            return;
        }
        self.send(
            Asked::Password,
            Command::ChangeAccountPassword {
                current: self.current.text().to_string().into(),
                new: self.new.text().to_string().into(),
            },
        );
        self.show();
    }

    fn show(self: &Rc<Self>) {
        let state = app().pro.borrow().clone();
        let Some(account) = &state.account else { return };
        let task = state.account_task.filter(|task| *task != AccountTask::LookingUp);
        self.name.set_label(&account.name);
        self.line
            .set_label(&line_text(&account::line(account, now_ms(), utc_offset_s())));
        say(&self.until, account::works_until(account).map(works_until_text));

        let all = account::devices(state.account_devices.as_deref().unwrap_or_default(), now_ms());
        self.devices_title.set_label(&match account.limit {
            Some(limit) if !all.is_empty() => trf(
                "Devices ({count} of {limit})",
                &[("count", &all.len().to_string()), ("limit", &limit.to_string())],
            ),
            _ => tr("Devices"),
        });
        for row in self.rows.borrow_mut().drain(..) {
            self.devices.remove(&row);
        }
        let mut rows = Vec::new();
        for device in &all {
            let out = (!device.here).then(|| {
                let out = small_pill(&tr("Sign Out"));
                out.set_sensitive(task.is_none());
                let (weak, id) = (Rc::downgrade(self), device.id.clone());
                out.connect_clicked(move |_| {
                    if let Some(sheet) = weak.upgrade() {
                        let device = Some(id.clone());
                        sheet.send(Asked::Devices, Command::SignOutAccountDevices { device });
                    }
                });
                out
            });
            rows.push(device_row(device, out.as_ref()));
        }
        if all.is_empty() && task == Some(AccountTask::LoadingDevices) {
            let spinner = gtk::Spinner::builder().spinning(true).build();
            spinner.set_margin_top(16);
            spinner.set_margin_bottom(16);
            let row = adw::PreferencesRow::builder()
                .activatable(false)
                .focusable(false)
                .child(&spinner)
                .build();
            rows.push(row.upcast());
        }
        for row in &rows {
            self.devices.add(row);
        }
        *self.rows.borrow_mut() = rows;
        self.others.set_visible(all.len() > 1);
        self.others.set_sensitive(task.is_none());

        let filled = !self.current.text().is_empty() && !self.new.text().is_empty();
        self.change.set_sensitive(filled && task.is_none());
        self.add_code.set_visible(state.codes && !state.active);
        self.delete.set_sensitive(task.is_none());
        popups::fit_height(&self.dialog, &self.view, WIDTH);
    }

    fn answered(self: &Rc<Self>) {
        let state = app().pro.borrow().clone();
        let gone = state.account.as_ref();
        if gone.is_none_or(|a| a.state == jf_core::AccountState::SignedOut) {
            // Deleted, or signed out meanwhile: the line in Settings says it.
            self.dialog.close();
            return;
        }
        if let Some((asked, at)) = self.sent.get() {
            match account::ended(&state, at) {
                Ended::Not => {}
                Ended::Failed(error) => {
                    self.sent.set(None);
                    let problem = match asked {
                        Asked::Devices => &self.devices_problem,
                        Asked::Password => &self.password_problem,
                        Asked::Deletion => &self.delete_problem,
                    };
                    say(problem, Some(error_text(error, &state)));
                }
                Ended::Done | Ended::SignedOut => {
                    self.sent.set(None);
                    if asked == Asked::Password {
                        self.current.set_text("");
                        self.new.set_text("");
                        say(&self.password_done, Some(tr("Your password is changed.")));
                    }
                }
            }
        }
        self.show();
    }

    /// Delete Account… asks, with the password.
    async fn ask_to_delete(self: Rc<Self>) {
        let Some(name) = app().pro.borrow().account.as_ref().map(|a| a.name.clone()) else {
            return;
        };
        let question = adw::AlertDialog::new(
            Some(&trf("Delete the Account “{name}”?", &[("name", &name)])),
            Some(&tr(
                "Its name, devices and history are deleted from the Jellyfesh Pro server, and its Pro ends. This can’t be undone.",
            )),
        );
        let password = gtk::PasswordEntry::builder()
            .show_peek_icon(true)
            .activates_default(true)
            .placeholder_text(tr("Password"))
            .build();
        password.update_property(&[gtk::accessible::Property::Label(&tr("Password"))]);
        question.set_extra_child(Some(&password));
        question.add_response("cancel", &tr("Cancel"));
        question.add_response("delete", &tr("Delete Account"));
        question.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
        question.set_response_enabled("delete", false);
        question.set_close_response("cancel");
        let asks = question.downgrade();
        password.connect_changed(move |password| {
            if let Some(question) = asks.upgrade() {
                question.set_response_enabled("delete", !password.text().is_empty());
            }
        });
        if popups::ask(&question, Some(&self.dialog)).await == "delete" {
            let password = password.text().to_string().into();
            self.send(Asked::Deletion, Command::DeleteAccount { password });
            self.show();
        }
    }
}

/// Sign Out… asks first.
pub fn sign_out() {
    spawn(async {
        let a = app();
        let Some(account) = a.pro.borrow().account.clone() else {
            return;
        };
        // Signed out by the server already, it is only forgotten here.
        if account.state == jf_core::AccountState::SignedOut {
            a.send(Command::LeaveAccount);
            return;
        }
        let question = adw::AlertDialog::new(
            Some(&trf("Sign Out of “{name}”?", &[("name", &account.name)])),
            Some(&tr(
                "Pro features stop on this device until you sign in again. Your music stays.",
            )),
        );
        question.add_response("cancel", &tr("Cancel"));
        question.add_response("sign-out", &tr("Sign Out"));
        question.set_response_appearance("sign-out", adw::ResponseAppearance::Destructive);
        question.set_close_response("cancel");
        let parent = a.window.borrow().upgrade();
        if popups::ask(&question, parent.as_ref()).await == "sign-out" {
            a.send(Command::LeaveAccount);
        }
    });
}

/// Has the app show a state of the account that is hard to come by, to look at it
/// (docs/linux.md): `what` is its parts with commas between them. Only debug builds can;
/// the core knows nothing of it, and says what is so at its next word.
#[cfg(debug_assertions)]
pub fn pretend(what: &str) {
    use jf_core::{AccountState, ProAccount, ProCodeStatus, ProSource, SignUp};
    const DAY: i64 = 86_400_000;
    let now = now_ms();
    let a = app();
    let mut pro = ProSnapshot::clone(&a.pro.borrow());
    pro.version += 1;
    pro.preview = false;
    pro.accounts = true;
    pro.codes = true;
    pro.signs_in = true;
    pro.account = None;
    pro.code = None;
    pro.account_task = None;
    pro.account_error = None;
    pro.account_wait_ms = None;
    pro.account_devices = None;
    let device = |id: &str, platform: &str, os: &str, model: &str, minutes: i64, here: bool| AccountDevice {
        id: id.into(),
        platform: platform.into(),
        os: os.into(),
        model: model.into(),
        app: "0.2.0".into(),
        first_ms: now - 40 * DAY,
        last_ms: now - minutes * 60_000,
        this_device: here,
    };
    let devices = vec![
        device("1", "linux", "GNOME 51", "", 0, true),
        device("2", "macos", "macOS 15.2", "Mac14,2", 200, false),
        device("3", "android", "Android 16", "Pixel 9", 4_000, false),
    ];
    for part in what.split(',') {
        let state = match part {
            "on" | "temporary" | "ends" => Some(AccountState::On),
            "no-pro" => Some(AccountState::NoPro),
            "checking" => Some(AccountState::Checking),
            "unchecked" => Some(AccountState::Unchecked),
            "paused" => Some(AccountState::Paused),
            "expired" => Some(AccountState::Expired),
            "signed-out" => Some(AccountState::SignedOut),
            _ => None,
        };
        if let Some(state) = state {
            pro.account = Some(ProAccount {
                name: "mira".into(),
                state,
                checked_at_ms: now,
                until_ms: Some(now + 12 * DAY),
                problem: (state == AccountState::Paused).then_some(CodeProblem::Unavailable),
                expires_ms: match part {
                    "ends" => Some(now + 30 * DAY),
                    "expired" => Some(now - DAY),
                    _ => None,
                },
                devices: 3,
                limit: Some(3),
                from_code: false,
                temporary_password: part == "temporary",
            });
        }
        match part {
            "code" => {
                pro.code = Some(ProCodeStatus {
                    suffix: "ABCDE".into(),
                    state: jf_core::CodeState::On,
                    checked_at_ms: now,
                    until_ms: None,
                    problem: None,
                    check_at_launch: true,
                    expires_ms: None,
                    signed_in: true,
                });
            }
            "devices" => pro.account_devices = Some(devices.clone()),
            "limit" => {
                pro.account_devices = Some(devices[1..].to_vec());
                pro.account_error = Some(AccountError::Limit);
            }
            "wrong" => pro.account_error = Some(AccountError::Wrong),
            "tries" => {
                pro.account_error = Some(AccountError::TooManyTries);
                pro.account_wait_ms = Some(15 * 60_000);
            }
            "no-server" => pro.account_error = Some(AccountError::NoServer),
            "signing-in" => pro.account_task = Some(AccountTask::SigningIn),
            "making" => pro.account_task = Some(AccountTask::Making),
            "loading" => pro.account_task = Some(AccountTask::LoadingDevices),
            "with-code" => pro.sign_up = Some(SignUp::WithCode),
            "closed" => pro.sign_up = Some(SignUp::Closed),
            "open" => pro.sign_up = Some(SignUp::Open),
            _ => {}
        }
    }
    let works = pro
        .account
        .as_ref()
        .is_some_and(|account| matches!(account.state, AccountState::On | AccountState::Unchecked));
    pro.active = works || pro.code.is_some();
    pro.source = match (&pro.account, &pro.code) {
        (Some(account), _) if works => ProSource::Account {
            name: account.name.clone(),
        },
        (_, Some(code)) => ProSource::Code {
            suffix: code.suffix.clone(),
        },
        _ => ProSource::None,
    };
    *a.pro.borrow_mut() = std::sync::Arc::new(pro);
    a.announce(&Change::Pro);
}

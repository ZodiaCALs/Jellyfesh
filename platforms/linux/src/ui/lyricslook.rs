//! How the lyrics look (ADR-0059): the rows of Settings › Appearance › Lyrics.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use jf_core::Settings;

use crate::logic::appearance::{lyrics_percent, lyrics_percents, lyrics_scale_at};
use crate::ui::i18n::{tr, trf};
use crate::ui::prefs::{Throttle, block_row, follow_settings, slider};

/// How often the slider sends its value while it moves.
const SLIDER_STEP: Duration = Duration::from_millis(80);

/// Changes the lyrics' settings: tries them or keeps them at once, as the
/// place that shows the rows does.
pub type Change = Rc<dyn Fn(&dyn Fn(&mut Settings))>;

/// Lyrics Size: a slider between a small and a large A, with its value beside
/// the title; a double click on it is the size it starts with.
pub fn size_row(change: &Change) -> adw::PreferencesRow {
    let (from, to, step) = lyrics_percents();
    let title = tr("Lyrics Size");
    let scale = slider(gtk::Orientation::Horizontal, (from, to, step));
    scale.set_hexpand(true);
    scale.set_draw_value(false);
    scale.add_css_class("line-scale");
    scale.update_property(&[gtk::accessible::Property::Label(&title)]);
    let end = |class: &str| {
        let letter = gtk::Label::builder()
            .label("A")
            .accessible_role(gtk::AccessibleRole::Presentation)
            .build();
        letter.add_css_class("scale-end");
        letter.add_css_class(class);
        letter
    };
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    line.append(&end("small-letter"));
    line.append(&scale);
    line.append(&end("large-letter"));
    let row = block_row(&title, true, &line);
    let value = gtk::Label::builder().xalign(1.0).build();
    value.add_css_class("scale-value");
    value.add_css_class("numeric");
    if let Some(content) = row.child().and_downcast::<gtk::Box>()
        && let Some(heading) = content.first_child()
    {
        content.remove(&heading);
        heading.set_hexpand(true);
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        head.append(&heading);
        head.append(&value);
        content.prepend(&head);
    }

    let send = {
        let change = change.clone();
        Rc::new(Throttle::every(SLIDER_STEP, move |scale: f32| {
            change(&move |s| s.lyrics_scale = scale);
        }))
    };
    let quiet = Rc::new(Cell::new(false));
    let (shown, sent, guard) = (value.downgrade(), send.clone(), quiet.clone());
    scale.connect_value_changed(move |s| {
        let size = lyrics_scale_at(s.value());
        let text = trf("{percent} %", &[("percent", &lyrics_percent(size).to_string())]);
        s.update_property(&[gtk::accessible::Property::ValueText(&text)]);
        if let Some(value) = shown.upgrade() {
            value.set_label(&text);
        }
        if !guard.get() {
            sent.push(size);
        }
    });
    let twice = gtk::GestureClick::builder()
        .propagation_phase(gtk::PropagationPhase::Capture)
        .build();
    let whole = scale.downgrade();
    twice.connect_pressed(move |click, presses, _, _| {
        if presses == 2
            && let Some(scale) = whole.upgrade()
        {
            click.set_state(gtk::EventSequenceState::Claimed);
            scale.set_value(100.0);
        }
    });
    scale.add_controller(twice);
    let shown = scale.downgrade();
    follow_settings(&scale, quiet, move |s| {
        if let Some(scale) = shown.upgrade()
            && !send.busy()
        {
            scale.set_value(f64::from(lyrics_percent(s.lyrics_scale)));
            // The first time the value may be the one it has: say it all the same.
            scale.emit_by_name::<()>("value-changed", &[]);
        }
    });
    row
}

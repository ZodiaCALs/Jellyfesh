//! The player bar's three columns (docs/ui.md, the player bar, v0.0.9):
//! the artwork and lines with the heart after them (v0.0.10), the
//! transport, and the tools. The tools keep their own width and the heart
//! its 36 px; the other two share the rest as `layout::bar_columns` says:
//! the artwork and lines up to 280 px first, then the transport up to 340,
//! then the artwork and lines again. Each child is given its column and no
//! more, so none runs into the next.

use std::cell::Cell;

use gtk::subclass::prelude::*;
use gtk::{glib, prelude::*};

use crate::logic::layout;

mod imp {
    use super::*;

    #[derive(Debug, Default)]
    pub struct BarColumns {
        /// Between the columns.
        pub gap: Cell<i32>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for BarColumns {
        const NAME: &'static str = "JfBarColumns";
        type Type = super::BarColumns;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("barcolumns");
        }
    }

    impl ObjectImpl for BarColumns {
        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for BarColumns {
        fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            let Some([lines, transport, tools]) = self.obj().columns() else {
                return (0, 0, -1, -1);
            };
            if orientation == gtk::Orientation::Horizontal {
                let gaps = 2 * self.gap.get();
                let (lines_min, _, _, _) = lines.measure(orientation, -1);
                let (transport_min, _, _, _) = transport.measure(orientation, -1);
                let (tools_min, tools_natural, _, _) = tools.measure(orientation, -1);
                let transport_min = transport_min.max(layout::BAR_TRANSPORT_MIN);
                return (
                    lines_min + transport_min + tools_min + gaps,
                    layout::BAR_LINES_COMFORTABLE
                        + layout::BAR_HEART
                        + layout::BAR_TRANSPORT_MAX
                        + tools_natural
                        + gaps,
                    -1,
                    -1,
                );
            }
            let (mut min, mut natural) = (0, 0);
            for child in [lines, transport, tools] {
                let (m, n, _, _) = child.measure(orientation, -1);
                min = min.max(m);
                natural = natural.max(n);
            }
            (min, natural, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _baseline: i32) {
            let obj = self.obj();
            let Some([lines, transport, tools]) = obj.columns() else {
                return;
            };
            let (tools_min, tools_natural, _, _) = tools.measure(gtk::Orientation::Horizontal, -1);
            let (transport_min, _, _, _) = transport.measure(gtk::Orientation::Horizontal, -1);
            let tools_width = tools_natural.min(width).max(tools_min);
            let gap = self.gap.get();
            let columns = layout::bar_columns(width, tools_width, gap, transport_min);
            let rtl = obj.direction() == gtk::TextDirection::Rtl;
            let place = |child: &gtk::Widget, x: i32, w: i32| {
                let x = if rtl { width - x - w } else { x };
                child.size_allocate(&gtk::Allocation::new(x, 0, w, height), -1);
            };
            let first = columns.lines + layout::BAR_HEART;
            place(&lines, 0, first);
            place(&transport, first + gap, columns.transport);
            place(&tools, width - tools_width, tools_width);
        }
    }
}

glib::wrapper! {
    pub struct BarColumns(ObjectSubclass<imp::BarColumns>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl BarColumns {
    /// The artwork and lines (with the heart), the transport and the tools,
    /// `gap` apart.
    pub fn new(
        lines: &impl IsA<gtk::Widget>,
        transport: &impl IsA<gtk::Widget>,
        tools: &impl IsA<gtk::Widget>,
        gap: i32,
    ) -> BarColumns {
        let row: BarColumns = glib::Object::new();
        row.imp().gap.set(gap);
        lines.as_ref().set_parent(&row);
        transport.as_ref().set_parent(&row);
        tools.as_ref().set_parent(&row);
        row
    }

    /// Changes the space between the columns (narrow bars have less).
    pub fn set_gap(&self, gap: i32) {
        if self.imp().gap.replace(gap) != gap {
            self.queue_resize();
        }
    }

    fn columns(&self) -> Option<[gtk::Widget; 3]> {
        let lines = self.first_child()?;
        let transport = lines.next_sibling()?;
        let tools = transport.next_sibling()?;
        Some([lines, transport, tools])
    }
}

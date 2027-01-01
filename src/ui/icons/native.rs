use super::{Icon, instrument, vocal};
use eframe::egui::{Image, Vec2};
use std::cell::Cell;

thread_local! {
    static INSTRUMENT: Cell<Option<bool>> = const { Cell::new(None) };
}

pub(crate) fn with_instrument_icons<T>(instrument: bool, draw: impl FnOnce() -> T) -> T {
    struct Restore(Option<bool>);
    impl Drop for Restore {
        fn drop(&mut self) {
            INSTRUMENT.set(self.0);
        }
    }
    let _restore = Restore(INSTRUMENT.replace(Some(instrument)));
    draw()
}

pub(super) fn glyph(icon: Icon, selected: bool) -> Option<(Image<'static>, Vec2)> {
    if let Icon::Detail(mark) = icon {
        return Some(mark.glyph());
    }
    if matches!(
        icon,
        Icon::Undo
            | Icon::Redo
            | Icon::Pointer
            | Icon::Pencil
            | Icon::Eraser
            | Icon::Visibility
            | Icon::Magnifier
            | Icon::MoreVertical
    ) {
        return instrument::glyph(icon, selected);
    }
    match INSTRUMENT.get() {
        Some(false) => vocal::glyph(icon),
        Some(true) => instrument::glyph(icon, selected),
        None => None,
    }
}

//! Customize dock (Settings, Look & feel): opens the viewer's toolbar
//! arrangement sheet (which PDF tools sit on the dock, in what order), the
//! same one More tools reaches. Kotlin's Settings row opens `CustomizeDock`,
//! which arranges that same dock; the choice lives in `ViewerPrefs::bar`.

use std::cell::RefCell;

use rust_glass::prelude::*;

use crate::kit::rows::{List, Row};
use crate::mock::Data;
use crate::screens::viewer::customize::Customize;

thread_local! {
    static SHEET: RefCell<Customize> = RefCell::new(Customize::default());
}

/// The "Customize dock" row; draws the sheet while it is open.
pub fn row(ui: &mut Ui, list: &mut List, data: &mut Data) {
    let row = Row::new(crate::i18n::tr("settings_customize_dock"))
        .icon(Icon::Sliders, Color::BLUE)
        .note("Which tools sit on the PDF toolbar")
        .chevron();
    if list.nav(ui, row).clicked {
        SHEET.with(|s| s.borrow_mut().open = true);
    }
    SHEET.with(|s| s.borrow_mut().ui(ui.ctx, &mut data.viewer_prefs));
}

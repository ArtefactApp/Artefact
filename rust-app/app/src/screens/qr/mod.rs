//! QR codes: My QR code (a sheet over the desk), the scanner (a page) and
//! what the dock asks of them.
//!
//! The dock cannot reach these screens' state, so it asks through the
//! context ([`request_my_qr`]); [`overlays`] answers once a frame, from the
//! shell, over whatever page is shown.

pub mod art;
mod batch;
mod codes;
mod editor;
mod export;
mod my_qr;
mod payload;
mod scanner;

#[cfg(test)]
mod captures;
#[cfg(test)]
mod tests;

use rust_glass::prelude::*;

use crate::mock::Data;
use crate::shell::Nav;

pub use art::Style;
pub use my_qr::Phase;
pub use payload::{Kind, vcard, web_link};

/// The state of the QR screens.
#[derive(Default)]
pub struct State {
    pub my_qr: my_qr::MyQr,
    pub scanner: scanner::State,
    pub codes: codes::State,
}

/// What someone asked the QR screens to open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Request {
    #[default]
    None,
    MyQr,
}

fn key() -> Id {
    Id::new("artefact qr request")
}

/// Asks for My QR code to open over the current page.
pub fn request_my_qr(ctx: &mut Context) {
    ctx.set(key(), Request::MyQr);
    ctx.request_repaint();
}

/// The scanner page.
pub fn show_scanner(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    scanner::show(&mut state.scanner, ctx, area, nav, data);
}

/// The QR maker and its library (Tools, QR codes).
pub fn show_codes(state: &mut State, ctx: &mut Context, area: Rect, nav: &mut Nav, data: &mut Data) {
    codes::show(&mut state.codes, ctx, area, nav, data);
}

/// My QR code, its wave, and what was asked of it: once a frame, after the
/// page.
pub fn overlays(state: &mut State, ctx: &mut Context, data: &mut Data) {
    if ctx.get::<Request>(key()) == Request::MyQr {
        ctx.set(key(), Request::None);
        state.my_qr.open(data);
    }
    my_qr::show(&mut state.my_qr, ctx, data);
}

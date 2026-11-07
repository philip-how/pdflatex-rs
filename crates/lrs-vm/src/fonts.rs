//! Fonts (`tex.web` §572-592).  TFM loading belongs to the typesetting
//! milestone; only the frozen `\nullfont` selector exists here.

use crate::cmd::*;
use crate::eqtb::*;
use crate::ids::FontId;
use crate::registry::Registry;

pub fn register(r: &mut Registry) {
    r.frozen(
        FROZEN_NULL_FONT,
        "nullfont",
        SET_FONT,
        FontId::NULL.0 as i32,
    );
}

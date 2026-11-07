//! Primitive registration.
//!
//! Each owner module has a `register(r: &mut Registry)` function containing
//! the primitives it actually implements.  Nothing is registered as a stub:
//! an unimplemented primitive is simply undefined, so `\ifdefined` tells the
//! truth.

use crate::eqtb::{Eqtb, Level, Meaning, Payload};
use crate::ids::CsId;

pub struct Registry<'a> {
    eqtb: &'a mut Eqtb,
}

impl<'a> Registry<'a> {
    pub fn new(eqtb: &'a mut Eqtb) -> Registry<'a> {
        Registry { eqtb }
    }

    /// Define a primitive under its byte name.
    pub fn primitive(&mut self, name: &str, cmd: u16, value: i32) {
        let cs = self.eqtb.id_lookup(name.as_bytes());
        let p = cs.0 as usize;
        if p >= self.eqtb.meanings.len() {
            self.eqtb.meanings.resize(p + 1, Meaning::undefined());
        }
        self.eqtb.meanings[p] = Meaning {
            cmd,
            payload: Payload::for_command(cmd, value),
            level: Level::ONE,
        };
    }

    /// Fill one of the reserved frozen control-sequence ids (§226).
    pub fn frozen(&mut self, index: usize, name: &str, cmd: u16, value: i32) {
        let cs = CsId(index as u32);
        debug_assert_eq!(self.eqtb.name(cs), Some(name.as_bytes()));
        self.eqtb.set_frozen(
            index,
            cmd,
            Payload::for_command(cmd, value),
        );
    }
}

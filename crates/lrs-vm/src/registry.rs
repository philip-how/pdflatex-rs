//! Primitive registration and the per-command handler tables.
//!
//! Each owner module has a `register(r: &mut Registry)` function containing
//! the primitives it actually implements.  Nothing is registered as a stub:
//! an unimplemented primitive is simply undefined, so `\ifdefined` tells the
//! truth.  Modules also register the command handlers for their area, so a
//! new assignment or expansion never edits another module's dispatcher.

use crate::Vm;
use crate::eqtb::{Eqtb, Level, Meaning, Payload};
use crate::ids::CsId;

/// One assignment handler: prefix bits `a` and the resolved global flag.
pub type AssignHandler = fn(&mut Vm, i32, bool);
/// One expansion handler (§366).
pub type ExpandHandler = fn(&mut Vm);

const HANDLER_SLOTS: usize = 128;

/// Command-code to handler mapping.  This lives in `Vm`, not `State`: a
/// format snapshot reloads `State` and calls `init_primitives` to rebuild the
/// table.
#[derive(Clone)]
pub struct Handlers {
    assign: [Option<AssignHandler>; HANDLER_SLOTS],
    expand: [Option<ExpandHandler>; HANDLER_SLOTS],
}

impl Default for Handlers {
    fn default() -> Self {
        Handlers::new()
    }
}

impl Handlers {
    pub fn new() -> Handlers {
        Handlers {
            assign: [None; HANDLER_SLOTS],
            expand: [None; HANDLER_SLOTS],
        }
    }

    #[inline]
    pub fn assign(&self, cmd: u16) -> Option<AssignHandler> {
        self.assign.get(cmd as usize).copied().flatten()
    }

    #[inline]
    pub fn expand(&self, cmd: u16) -> Option<ExpandHandler> {
        self.expand.get(cmd as usize).copied().flatten()
    }
}

pub struct Registry<'a> {
    eqtb: &'a mut Eqtb,
    handlers: &'a mut Handlers,
}

impl<'a> Registry<'a> {
    pub fn new(eqtb: &'a mut Eqtb, handlers: &'a mut Handlers) -> Registry<'a> {
        Registry { eqtb, handlers }
    }

    /// Define a primitive under its byte name.
    pub fn primitive(&mut self, name: &str, cmd: u16, value: i32) {
        self.eqtb.primitive_names.insert(name.as_bytes().to_vec());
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
        // pdfTeX `prim_lookup`: the permanent primitive meaning.
        self.eqtb
            .primitives
            .insert(name.as_bytes().to_vec(), (cmd, value));
    }

    /// Fill one of the reserved frozen control-sequence ids (§226).
    pub fn frozen(&mut self, index: usize, name: &str, cmd: u16, value: i32) {
        let cs = CsId(index as u32);
        debug_assert_eq!(self.eqtb.name(cs), Some(name.as_bytes()));
        self.eqtb
            .set_frozen(index, cmd, Payload::for_command(cmd, value));
        self.eqtb
            .primitives
            .entry(name.as_bytes().to_vec())
            .or_insert((cmd, value));
    }

    /// Register the handler for one assignment command code (§1208).
    pub fn assign_handler(&mut self, cmd: u16, handler: AssignHandler) {
        self.handlers.assign[cmd as usize] = Some(handler);
    }

    /// Register the handler for one expandable command code (§366).
    pub fn expand_handler(&mut self, cmd: u16, handler: ExpandHandler) {
        self.handlers.expand[cmd as usize] = Some(handler);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cmd::*;

    #[test]
    fn owner_modules_fill_the_handler_tables() {
        let vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        for cmd in [
            DEF,
            LET,
            DEF_CODE,
            ASSIGN_INT,
            ASSIGN_DIMEN,
            ASSIGN_GLUE,
            ASSIGN_MU_GLUE,
            REGISTER,
            TOKS_REGISTER,
            SET_BOX,
            ADVANCE,
            MULTIPLY,
            DIVIDE,
        ] {
            assert!(vm.handlers.assign(cmd).is_some(), "assign {cmd}");
        }
        for cmd in [
            EXPAND_AFTER,
            NO_EXPAND,
            CS_NAME,
            CONVERT,
            THE,
            INPUT,
            IF_TEST,
            FI_OR_ELSE,
        ] {
            assert!(vm.handlers.expand(cmd).is_some(), "expand {cmd}");
        }
    }
}

//! `pdflatex-rs --list-primitives`: report the primitives this build registers.
//!
//! `docs/trial/PRIMITIVES.md` derives its status column from this output
//! (`scripts/primitives/regenerate.sh`).  Only names passed to
//! `Registry::primitive` are listed; undefined control sequences, reserved
//! frozen ids and `\par` are not primitives.

use crate::Vm;
use crate::cmd::BATCH_MODE;

/// One line per registered primitive, sorted by byte name.
pub fn list() -> Result<Vec<u8>, crate::host::StartupError> {
    let vm = Vm::new(BATCH_MODE, true)?;
    let mut out = Vec::new();
    for name in &vm.state.eqtb.primitive_names {
        out.extend_from_slice(name);
        out.push(b'\n');
    }
    Ok(out)
}

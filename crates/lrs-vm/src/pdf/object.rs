//! Conventional PDF objects, cross-reference table and trailer (§9).
//!
//! The store is deliberately small and typed: slot indices are PDF object
//! numbers (`1..`), never TeX nodes or font numbers.  A reserved slot starts
//! unfilled; `finish` refuses to emit a file while a reserved slot is still
//! unfilled.  This is the design's "never emit unfilled reserved slots as
//! in-use empty objects" rule.

/// A PDF object number.  `0` is the null object and is never stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PdfObjId(pub u32);

impl PdfObjId {
    pub fn number(self) -> u32 {
        self.0
    }
}

/// An indirect reference (`<number> 0 R`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PdfRef(pub PdfObjId);

impl std::fmt::Display for PdfRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} 0 R", self.0.0)
    }
}

/// A document-owned object table.  Bodies are conventional object payloads;
/// the `N 0 obj` wrapper and final `endobj` are added by `finish`.
pub struct ObjectStore {
    slots: Vec<Option<Vec<u8>>>,
}

impl ObjectStore {
    pub fn new() -> ObjectStore {
        ObjectStore { slots: Vec::new() }
    }

    /// Reserve an object number and leave its body unfilled.
    pub fn reserve(&mut self) -> PdfObjId {
        self.slots.push(None);
        PdfObjId(self.slots.len() as u32)
    }

    /// Fill a previously reserved slot.
    pub fn put(&mut self, id: PdfObjId, body: Vec<u8>) {
        let index = id.0 as usize;
        assert!(
            index > 0 && index <= self.slots.len(),
            "invalid PDF object id"
        );
        self.slots[index - 1] = Some(body);
    }

    /// Allocate and fill one object.
    pub fn add(&mut self, body: Vec<u8>) -> PdfObjId {
        let id = self.reserve();
        self.put(id, body);
        id
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    #[cfg(test)]
    pub fn bodies(&self) -> impl Iterator<Item = &Vec<u8>> {
        self.slots.iter().flatten()
    }

    /// Serialize the header, every filled object, the conventional `xref`
    /// table and the trailer.  `catalog` must be a filled object.
    pub fn finish(self, catalog: PdfObjId, major: i32, minor: i32) -> Result<Vec<u8>, String> {
        for (index, slot) in self.slots.iter().enumerate() {
            if slot.is_none() {
                return Err(format!(
                    "reserved PDF object {} was never filled",
                    index + 1
                ));
            }
        }
        let mut out =
            Vec::with_capacity(256 + self.slots.iter().flatten().map(Vec::len).sum::<usize>());
        out.extend_from_slice(format!("%PDF-{major}.{minor}\n").as_bytes());
        // Binary marker, as pdfTeX writes; not semantically meaningful.
        out.extend_from_slice(b"%\xE2\xE3\xCF\xD3\n");

        let mut offsets = vec![0usize; self.slots.len() + 1];
        for (index, body) in self.slots.iter().enumerate() {
            let number = index + 1;
            offsets[number] = out.len();
            out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
            out.extend_from_slice(body.as_ref().expect("checked above"));
            out.extend_from_slice(b"\nendobj\n");
        }

        let xref_offset = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n", self.slots.len() + 1).as_bytes());
        out.extend_from_slice(b"0000000000 65535 f \n");
        for entry in offsets.iter().skip(1) {
            out.extend_from_slice(format!("{entry:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root {} 0 R >>\nstartxref\n{}\n%%EOF\n",
                self.slots.len() + 1,
                catalog.0,
                xref_offset
            )
            .as_bytes(),
        );
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unfilled_slots_are_rejected() {
        let mut store = ObjectStore::new();
        let reserved = store.reserve();
        let catalog = store.add(b"<< /Type /Catalog >>".to_vec());
        let error = store.finish(catalog, 1, 4).unwrap_err();
        assert!(error.contains(&format!("object {}", reserved.number())));
    }

    #[test]
    fn conventional_xref_points_at_each_object() {
        let mut store = ObjectStore::new();
        let first = store.add(b"<< /A 1 >>".to_vec());
        let catalog = store.add(b"<< /Type /Catalog >>".to_vec());
        let bytes = store.finish(catalog, 1, 4).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.starts_with("%PDF-1.4\n"));
        let first_offset = bytes
            .windows(b"1 0 obj".len())
            .position(|w| w == b"1 0 obj")
            .unwrap();
        assert!(text.contains(&format!("{first_offset:010} 00000 n")));
        assert!(text.contains(&format!("/Root {} 0 R", catalog.number())));
        assert_eq!(first.number(), 1);
    }
}

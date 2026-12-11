//! pdfTeX's per-font PDF dictionary attributes and built-in-ToUnicode
//! suppression (`pdftex.web:17215-17218`, `:35375-35415`).
//!
//! Both C arrays are runtime-only: `store_fmt_file` does not write them and
//! the `@x tex.ch` undump initialization sets every slot back to the empty
//! string/false (`pdftex.ch:183-215`, `:302-334`).  They therefore live
//! outside the serialized `State` and are cleared by `load_format`, exactly
//! like the other pdfTeX font C arrays.

use std::collections::BTreeSet;

use crate::Vm;
use crate::ids::FontId;

/// `pdf_font_attr`/`pdf_font_nobuiltin_tounicode`, keyed by internal font
/// number.
#[derive(Default)]
#[derive(Clone)]
pub struct FontAttrStore {
    /// `pdf_font_attr[k]`: exact PDF dictionary bytes from `scan_pdf_ext_toks`.
    /// `None` and `Some(empty)` are both the source's empty string and are
    /// not printed; `\pdffontattr` replaces, never appends.
    attrs: Vec<Option<Vec<u8>>>,
    /// `pdf_font_nobuiltin_tounicode[k]`: `\pdfnobuiltintounicode` is a
    /// one-way per-font flag.
    nobuiltin: Vec<bool>,
}

impl FontAttrStore {
    /// `pdf_font_attr[k] := tokens_to_string(def_ref)`.
    pub fn set_attr(&mut self, font: FontId, attr: Vec<u8>) {
        let index = font.0 as usize;
        if self.attrs.len() <= index {
            self.attrs.resize(index + 1, None);
        }
        self.attrs[index] = if attr.is_empty() { None } else { Some(attr) };
    }

    /// The source prints the attribute string only when it differs from the
    /// null string, i.e. when it is nonempty.
    pub fn attr(&self, font: FontId) -> Option<&[u8]> {
        self.attrs
            .get(font.0 as usize)
            .and_then(Option::as_deref)
            .filter(|attr| !attr.is_empty())
    }

    /// `pdf_font_nobuiltin_tounicode[k] := true`.
    pub fn set_nobuiltin(&mut self, font: FontId) {
        let index = font.0 as usize;
        if self.nobuiltin.len() <= index {
            self.nobuiltin.resize(index + 1, false);
        }
        self.nobuiltin[index] = true;
    }

    /// `pdffontnobuiltintounicode[fo->tex_font]` (`writefont.c:547-548`).
    pub fn nobuiltin(&self, font: FontId) -> bool {
        self.nobuiltin
            .get(font.0 as usize)
            .copied()
            .unwrap_or(false)
    }

    /// `load_fmt_file` starts every `pdf_font_attr` slot at `""` and every
    /// `pdf_font_nobuiltin_tounicode` slot at false (`pdftex.ch:214`,
    /// `:333`).
    pub fn reset(&mut self) {
        self.attrs.clear();
        self.nobuiltin.clear();
    }

    /// True only before any `\pdffontattr`/`\pdfnobuiltintounicode` call.
    /// Runtime C arrays are not in the structural state; the checkpoint
    /// profile asserts this default instead of dropping the values.
    pub(crate) fn is_empty(&self) -> bool {
        self.attrs.is_empty() && self.nobuiltin.is_empty()
    }
}

impl Vm {
    /// `<Output fonts definition>` (`pdftex.web:20103-20121`): for every used
    /// font sharing a PDF font resource with a representative, propagate a
    /// nonempty attribute to an empty side of the other.  If both sides are
    /// nonempty and differ the source warns and
    /// still writes the representative's original string (the warning text
    /// says it ignores the representative, matching `writefont.c`'s actual
    /// `pdffontattr[fo->tex_font]` read).
    ///
    /// Native resource sharing is by `pdf_font_map` identity + TFM name; an
    /// auto-expanded font first resolves to its base.  The representative is
    /// the first VM font that introduced the resource, exactly as
    /// `PdfDocument::use_font` records it.
    pub(crate) fn merge_pdf_font_attrs(&mut self) {
        let Some(doc) = self.pdf_doc.as_ref() else {
            return;
        };
        let canonicals: BTreeSet<u32> = doc.font_canonicals().into_iter().collect();
        let mut aliases = Vec::new();
        for index in 1..self.fonts.len() {
            let font = FontId(index as u32);
            if !self
                .font_expand
                .get(font)
                .map(|info| info.used)
                .unwrap_or(false)
            {
                continue;
            }
            // `pdf_font_auto_expand[f]`: the source stores the base font's
            // name on the expanded record and aliases its resource.
            let mut base = font;
            while let Some(outer) = self.font_expand.auto_expand_base(base) {
                base = outer;
            }
            let info = self.font(base);
            let is_pk = self.pdf_font_cache.is_pk_font(base);
            let target = doc
                .canonical_font_for(&info.name, info.size, is_pk)
                .unwrap_or(base.0);
            if target != font.0 && canonicals.contains(&target) {
                aliases.push((FontId(target), font));
            }
        }
        for (representative, alias) in aliases {
            let representative_attr = self.pdf_font_attrs.attr(representative).map(Vec::from);
            let alias_attr = self.pdf_font_attrs.attr(alias).map(Vec::from);
            match (representative_attr, alias_attr) {
                (None, Some(attr)) => {
                    self.pdf_font_attrs.set_attr(representative, attr);
                }
                (Some(attr), None) => {
                    self.pdf_font_attrs.set_attr(alias, attr);
                }
                (Some(representative_attr), Some(alias_attr))
                    if representative_attr != alias_attr =>
                {
                    // `pdf_warning("\pdffontattr", "fonts ", true, false)`
                    // then both identifiers, the explanation and two newlines
                    // (`pdftex.web:20114-20120`).
                    self.pdf_warning_web("\\pdffontattr", b"fonts ", true, false);
                    self.print_font_identifier(representative);
                    self.print_str(" and ");
                    self.print_font_identifier(alias);
                    self.print_str(
                        " have conflicting attributes; I will ignore the attributes assigned to ",
                    );
                    self.print_font_identifier(representative);
                    self.print_ln();
                    self.print_ln();
                }
                _ => {}
            }
        }
    }

    /// Pure read-only counterpart of [`Vm::merge_pdf_font_attrs`] for
    /// paused-owner preview export.  Returns `Ok(None)` without allocation
    /// when no `\pdffontattr` or `\pdfnobuiltintounicode` entries exist, and
    /// fails closed if an alias carries a conflicting attribute against its
    /// canonical representative.
    pub(crate) fn merged_pdf_font_attrs_for_preview(&self) -> Result<Option<FontAttrStore>, String> {
        if self.pdf_font_attrs.is_empty() {
            return Ok(None);
        }
        let Some(doc) = self.pdf_doc.as_ref() else {
            return Ok(None);
        };
        let canonicals: BTreeSet<u32> = doc.font_canonicals().into_iter().collect();
        let mut merged: Option<FontAttrStore> = None;
        for index in 1..self.fonts.len() {
            let font = FontId(index as u32);
            if !self
                .font_expand
                .get(font)
                .map(|info| info.used)
                .unwrap_or(false)
            {
                continue;
            }
            let mut base = font;
            while let Some(outer) = self.font_expand.auto_expand_base(base) {
                base = outer;
            }
            let info = self.font(base);
            let is_pk = self.pdf_font_cache.is_pk_font(base);
            let target = doc
                .canonical_font_for(&info.name, info.size, is_pk)
                .unwrap_or(base.0);
            if target != font.0 && canonicals.contains(&target) {
                let representative = FontId(target);
                let store = merged.as_ref().unwrap_or(&self.pdf_font_attrs);
                let rep_attr = store.attr(representative).map(Vec::from);
                let alias_attr = store.attr(font).map(Vec::from);
                match (rep_attr, alias_attr) {
                    (None, Some(attr)) => {
                        merged
                            .get_or_insert_with(|| self.pdf_font_attrs.clone())
                            .set_attr(representative, attr);
                    }
                    (Some(attr), None) => {
                        merged
                            .get_or_insert_with(|| self.pdf_font_attrs.clone())
                            .set_attr(font, attr);
                    }
                    (Some(rep), Some(alias)) if rep != alias => {
                        return Err(format!(
                            "conflicting \\pdffontattr between canonical font {} and alias {}",
                            representative.0, font.0
                        ));
                    }
                    _ => {}
                }
            }
        }
        Ok(merged)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_attribute_clears_and_is_never_printed() {
        let mut store = FontAttrStore::default();
        store.set_attr(FontId(3), b"/Foo (x)".to_vec());
        assert_eq!(store.attr(FontId(3)), Some(b"/Foo (x)".as_slice()));
        store.set_attr(FontId(3), Vec::new());
        assert_eq!(store.attr(FontId(3)), None);
    }

    #[test]
    fn reset_matches_the_source_undump_initialization() {
        let mut store = FontAttrStore::default();
        store.set_attr(FontId(3), b"/Foo".to_vec());
        store.set_nobuiltin(FontId(3));
        assert!(store.nobuiltin(FontId(3)));
        store.reset();
        assert_eq!(store.attr(FontId(3)), None);
        assert!(!store.nobuiltin(FontId(3)));
    }

    #[test]
    fn genuine_format_round_trip_clears_attributes_but_keeps_the_glyph_map() {
        use crate::cmd::BATCH_MODE;
        use crate::tounicode::GlyphUnicodeValue;

        let dir = std::env::temp_dir().join(format!(
            "pdflatex-rs-font-attr-format-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let name = dir.join("fmt").to_string_lossy().into_owned();

        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.job_name = name.clone();
        vm.pdf
            .glyph_to_unicode
            .define(b"persisted", b"0041");
        vm.pdf_font_attrs
            .set_attr(FontId(3), b"/Persisted (yes)".to_vec());
        vm.pdf_font_attrs.set_nobuiltin(FontId(3));
        vm.store_fmt_file();

        let mut loaded = Vm::new(BATCH_MODE, true).expect("test startup environment");
        loaded
            .load_format(&name)
            .expect("load freshly dumped format");
        assert_eq!(loaded.pdf_font_attrs.attr(FontId(3)), None);
        assert!(!loaded.pdf_font_attrs.nobuiltin(FontId(3)));
        assert_eq!(
            loaded.pdf.glyph_to_unicode.get(b"persisted"),
            Some(&GlyphUnicodeValue::Numeric(0x41)),
            "persistent GlyphToUnicode state must survive the same load"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

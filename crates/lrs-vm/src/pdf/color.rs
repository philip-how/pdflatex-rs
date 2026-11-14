//! Runtime pdfTeX color stacks (`utils.c:1000-1280`, `pdftex.web:18599-18660`).
//!
//! pdfTeX keeps these in C globals: they are created lazily, persist across
//! pages within one job, and are never written to a format file.  Every entry
//! has two independent states, `page_stack`/`page_current` and
//! `form_stack`/`form_current`; `page_mode` selects which one set/push/pop/
//! current use.  `form_init` is the original literal for a new stack.
//! Stack 0 is the implicit default with current content `0 g 0 G`,
//! `direct_always`, and page-start replay enabled; user stacks allocated by
//! `\pdfcolorstackinit` start at 1.
//!
//! The C source's `colorstackpagestart` is only called from
//! `pdfshipoutbegin(true)`, after `page_mode` has already been set true, and
//! its first statement returns when `page_mode` is true.  This is preserved
//! exactly: form stacks are not reset at page or form starts in the pinned
//! implementation.  A form that pushes leaves `form_current` changed for
//! later forms; only fresh stacks start from `form_init`.

use crate::nodes::LiteralMode;

pub const COLOR_DEFAULT: &[u8] = b"0 g 0 G";
/// `utils.c:1017`: the colorstack number is stored in a 16-bit field.
pub const MAX_COLORSTACKS: usize = 32_768;

#[derive(Clone, Debug)]
struct ColorStack {
    /// `page_stack`: saved page current values.  `None` is pdfTeX's NULL.
    page_stack: Vec<Option<Vec<u8>>>,
    /// `form_stack`: saved form current values.
    form_stack: Vec<Option<Vec<u8>>>,
    /// `page_current`: NULL, empty, or the saved C-string prefix.
    page_current: Option<Vec<u8>>,
    /// `form_current`: same representation for form output.
    form_current: Option<Vec<u8>>,
    /// `form_init`: value restored by `colorstackpagestart` if it were
    /// reachable (see module docs).
    form_init: Option<Vec<u8>>,
    literal_mode: LiteralMode,
    page_start: bool,
}

impl ColorStack {
    fn default_stack() -> ColorStack {
        let init = Some(COLOR_DEFAULT.to_vec());
        ColorStack {
            page_stack: Vec::new(),
            form_stack: Vec::new(),
            page_current: init.clone(),
            form_current: init.clone(),
            form_init: init,
            literal_mode: LiteralMode::DirectAlways,
            page_start: true,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ColorStacks {
    stacks: Vec<ColorStack>,
    /// C global `page_mode`: true while `pdf_ship_out` outputs a page,
    /// false while it outputs a Form XObject.
    page_mode: bool,
}

/// One literal emitted while replaying page-start color stacks.
pub struct StartPageLiteral {
    pub mode: LiteralMode,
    pub data: Vec<u8>,
}

/// `xstrdup(makecstring(s))` saves only bytes before the first NUL.
fn saved_content(mut data: Vec<u8>) -> Vec<u8> {
    if let Some(end) = data.iter().position(|&byte| byte == 0) {
        data.truncate(end);
    }
    data
}

impl ColorStacks {
    /// True only for the uninitialized C-global shape: no stack exists and
    /// no shipout has set `page_mode`.  The checkpoint profile asserts this
    /// instead of serializing color runtime state.
    pub(crate) fn is_pristine(&self) -> bool {
        self.stacks.is_empty() && !self.page_mode
    }
    /// `init_colorstacks`: stack 0 exists as soon as any stack operation or
    /// page start consults the table.
    fn ensure_init(&mut self) {
        if self.stacks.is_empty() {
            self.stacks.push(ColorStack::default_stack());
        }
    }

    /// `colorstackused`.
    pub fn used(&mut self) -> usize {
        self.ensure_init();
        self.stacks.len()
    }

    pub fn page_mode(&self) -> bool {
        self.page_mode
    }

    /// `pdfshipoutbegin(shipping_page)` (`utils.c:1357`): set the mode and,
    /// for a page, call the (effectively disabled) form-stack reset.
    pub fn begin_shipout(&mut self, shipping_page: bool) {
        self.page_mode = shipping_page;
        if shipping_page {
            self.colorstackpagestart();
        }
    }

    /// `colorstackpagestart` (`utils.c:1234`).  Kept source-exact; the only
    /// caller sets `page_mode=true`, so the body returns immediately.
    fn colorstackpagestart(&mut self) {
        if self.page_mode {
            return;
        }
        for entry in &mut self.stacks {
            entry.form_stack.clear();
            entry.form_current = entry.form_init.clone();
        }
    }

    /// `newcolorstack` (`utils.c:1083`).  Returns `None` for the source's
    /// "Too many color stacks" condition.  An empty initial content is
    /// stored as NULL, not as an empty string.
    pub fn new_stack(
        &mut self,
        initial: Vec<u8>,
        mode: LiteralMode,
        page_start: bool,
    ) -> Option<i32> {
        self.ensure_init();
        if self.stacks.len() == MAX_COLORSTACKS {
            return None;
        }
        let current = if initial.is_empty() {
            None
        } else {
            Some(saved_content(initial))
        };
        let index = self.stacks.len() as i32;
        self.stacks.push(ColorStack {
            page_stack: Vec::new(),
            form_stack: Vec::new(),
            page_current: current.clone(),
            form_current: current.clone(),
            form_init: current,
            literal_mode: mode,
            page_start,
        });
        Some(index)
    }

    pub fn mode(&self, stack: i32) -> Option<LiteralMode> {
        self.stacks
            .get(stack as usize)
            .map(|entry| entry.literal_mode)
    }

    /// `colorstackset`: stores the C-string prefix, including an empty string
    /// (which is not normalized to NULL).
    pub fn set(&mut self, stack: i32, data: Vec<u8>) -> LiteralMode {
        self.ensure_init();
        let entry = &mut self.stacks[stack as usize];
        if self.page_mode {
            entry.page_current = Some(saved_content(data));
        } else {
            entry.form_current = Some(saved_content(data));
        }
        entry.literal_mode
    }

    /// `colorstackpush`: an empty pushed content becomes NULL.
    pub fn push(&mut self, stack: i32, data: Vec<u8>) -> LiteralMode {
        self.ensure_init();
        let page_mode = self.page_mode;
        let entry = &mut self.stacks[stack as usize];
        let (saved, current) = if page_mode {
            (&mut entry.page_stack, &mut entry.page_current)
        } else {
            (&mut entry.form_stack, &mut entry.form_current)
        };
        saved.push(current.take());
        *current = if data.is_empty() {
            None
        } else {
            Some(saved_content(data))
        };
        entry.literal_mode
    }

    /// `colorstackpop`.  The bool reports the source's empty-stack warning;
    /// the content is the restored current value (empty means no literal).
    pub fn pop(&mut self, stack: i32) -> (LiteralMode, Option<Vec<u8>>, bool) {
        self.ensure_init();
        let page_mode = self.page_mode;
        let entry = &mut self.stacks[stack as usize];
        let (saved, current) = if page_mode {
            (&mut entry.page_stack, &mut entry.page_current)
        } else {
            (&mut entry.form_stack, &mut entry.form_current)
        };
        if saved.is_empty() {
            return (entry.literal_mode, None, true);
        }
        *current = saved.pop().flatten();
        let data = current.clone();
        (entry.literal_mode, data, false)
    }

    /// `colorstackcurrent`.  `None` and empty content both emit no literal.
    pub fn current(&mut self, stack: i32) -> (LiteralMode, Option<Vec<u8>>) {
        self.ensure_init();
        let page_mode = self.page_mode;
        let entry = &mut self.stacks[stack as usize];
        let current = if page_mode {
            &entry.page_current
        } else {
            &entry.form_current
        };
        (entry.literal_mode, current.clone())
    }

    /// `pdf_out_colorstack_startpage` plus `colorstackskippagestart`: replay
    /// every page-flagged stack whose current page value is neither NULL nor
    /// the default `0 g 0 G`.  This is page-side state only; forms have no
    /// equivalent start replay.
    pub fn start_page(&mut self) -> Vec<StartPageLiteral> {
        self.ensure_init();
        let mut out = Vec::new();
        for entry in &self.stacks {
            if !entry.page_start {
                continue;
            }
            let Some(data) = &entry.page_current else {
                continue;
            };
            if data.is_empty() || data.as_slice() == COLOR_DEFAULT {
                continue;
            }
            out.push(StartPageLiteral {
                mode: entry.literal_mode,
                data: data.clone(),
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_stack_zero_and_multiple_independent_stacks() {
        let mut stacks = ColorStacks::default();
        stacks.begin_shipout(true);
        assert_eq!(stacks.used(), 1);
        assert_eq!(
            stacks.current(0),
            (LiteralMode::DirectAlways, Some(COLOR_DEFAULT.to_vec()))
        );
        assert_eq!(
            stacks.new_stack(b"1 0 0 rg".to_vec(), LiteralMode::DirectPage, true),
            Some(1)
        );
        assert_eq!(
            stacks.new_stack(b"0 0 1 rg".to_vec(), LiteralMode::SetOrigin, false),
            Some(2)
        );
        stacks.set(1, b"0 1 0 rg".to_vec());
        assert_eq!(stacks.current(1).1, Some(b"0 1 0 rg".to_vec()));
        assert_eq!(stacks.current(2).1, Some(b"0 0 1 rg".to_vec()));
        assert_eq!(stacks.start_page().len(), 1, "only stack 1 is page-flagged");
    }

    #[test]
    fn push_pop_restores_and_empty_pop_warns_once() {
        let mut stacks = ColorStacks::default();
        stacks.begin_shipout(true);
        stacks.set(0, b"0 1 0 rg".to_vec());
        stacks.push(0, b"1 0 0 rg".to_vec());
        assert_eq!(stacks.current(0).1, Some(b"1 0 0 rg".to_vec()));
        let (_, data, warned) = stacks.pop(0);
        assert!(!warned);
        assert_eq!(data, Some(b"0 1 0 rg".to_vec()));
        let (_, data, warned) = stacks.pop(0);
        assert!(warned);
        assert_eq!(data, None);
        assert_eq!(stacks.current(0).1, Some(b"0 1 0 rg".to_vec()));
    }

    #[test]
    fn empty_push_is_null_and_does_not_replay() {
        let mut stacks = ColorStacks::default();
        stacks.begin_shipout(true);
        stacks.push(0, Vec::new());
        assert_eq!(stacks.current(0).1, None);
        assert!(stacks.start_page().is_empty());
        stacks.set(0, Vec::new());
        assert_eq!(stacks.current(0).1, Some(Vec::new()));
        assert!(stacks.start_page().is_empty(), "empty content emits nothing");
    }

    #[test]
    fn page_and_form_state_are_independent_and_form_survives_page_start() {
        let mut stacks = ColorStacks::default();
        stacks.begin_shipout(true);
        stacks.set(0, b"0 0 1 rg".to_vec());
        assert_eq!(stacks.current(0).1, Some(b"0 0 1 rg".to_vec()));
        stacks.begin_shipout(false);
        assert_eq!(stacks.current(0).1, Some(COLOR_DEFAULT.to_vec()));
        stacks.push(0, b"1 0 0 rg".to_vec());
        assert_eq!(stacks.current(0).1, Some(b"1 0 0 rg".to_vec()));
        // The source's start-of-page form reset is dead code (see module
        // docs), so the pushed form value remains current across pages.
        stacks.begin_shipout(true);
        assert_eq!(stacks.current(0).1, Some(b"0 0 1 rg".to_vec()));
        stacks.begin_shipout(false);
        assert_eq!(stacks.current(0).1, Some(b"1 0 0 rg".to_vec()));
    }
}

//! Runtime pdfTeX color stacks (`utils.c:1000-1280`, `pdftex.web:18599-18660`).
//!
//! pdfTeX keeps these in C globals: they are created lazily, persist across
//! pages within one job, and are never written to a format file.  Stack 0 is
//! the implicit default with current content `0 g 0 G`, `direct_always`, and
//! page-start replay enabled.  User stacks allocated by
//! `\pdfcolorstackinit` start at 1.  The page stack is shared by all pages of
//! a job; push/pop change the current value, and a stack marked `page`
//! replays its current content at the start of every page.  Form stacks are
//! not reachable until form XObjects exist, so this slice models the page
//! side only.

use crate::nodes::LiteralMode;

pub const COLOR_DEFAULT: &[u8] = b"0 g 0 G";
/// `utils.c:1017`: the colorstack number is stored in a 16-bit field.
pub const MAX_COLORSTACKS: usize = 32_768;

#[derive(Clone, Debug)]
struct ColorStack {
    /// `page_stack`: saved current values.  `None` is pdfTeX's NULL string.
    page_stack: Vec<Option<Vec<u8>>>,
    /// `page_current`: NULL, empty, or the saved C-string prefix.
    page_current: Option<Vec<u8>>,
    literal_mode: LiteralMode,
    page_start: bool,
}

impl ColorStack {
    fn default_stack() -> ColorStack {
        ColorStack {
            page_stack: Vec::new(),
            page_current: Some(COLOR_DEFAULT.to_vec()),
            literal_mode: LiteralMode::DirectAlways,
            page_start: true,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ColorStacks {
    stacks: Vec<ColorStack>,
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
        let page_current = if initial.is_empty() {
            None
        } else {
            Some(saved_content(initial))
        };
        let index = self.stacks.len() as i32;
        self.stacks.push(ColorStack {
            page_stack: Vec::new(),
            page_current,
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
        entry.page_current = Some(saved_content(data));
        entry.literal_mode
    }

    /// `colorstackpush`: an empty pushed content becomes NULL.
    pub fn push(&mut self, stack: i32, data: Vec<u8>) -> LiteralMode {
        self.ensure_init();
        let entry = &mut self.stacks[stack as usize];
        entry.page_stack.push(entry.page_current.take());
        entry.page_current = if data.is_empty() {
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
        let entry = &mut self.stacks[stack as usize];
        if entry.page_stack.is_empty() {
            return (entry.literal_mode, None, true);
        }
        entry.page_current = entry.page_stack.pop().flatten();
        let data = entry.page_current.clone();
        (entry.literal_mode, data, false)
    }

    /// `colorstackcurrent`.  `None` and empty content both emit no literal.
    pub fn current(&mut self, stack: i32) -> (LiteralMode, Option<Vec<u8>>) {
        self.ensure_init();
        let entry = &mut self.stacks[stack as usize];
        (entry.literal_mode, entry.page_current.clone())
    }

    /// `pdf_out_colorstack_startpage` plus `colorstackskippagestart`: replay
    /// every page-flagged stack whose current value is neither NULL nor the
    /// default `0 g 0 G`.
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
        stacks.push(0, Vec::new());
        assert_eq!(stacks.current(0).1, None);
        assert!(stacks.start_page().is_empty());
        stacks.set(0, Vec::new());
        assert_eq!(stacks.current(0).1, Some(Vec::new()));
        assert!(stacks.start_page().is_empty(), "empty content emits nothing");
    }
}

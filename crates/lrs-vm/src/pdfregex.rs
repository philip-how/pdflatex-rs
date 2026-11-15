//! `\pdfmatch` / `\pdflastmatch` (`pdftex.web` §50, `utils.c:810-878`).
//!
//! The source implementation compiles the pattern with POSIX
//! `regcomp(REG_EXTENDED)` (plus `REG_ICASE` for `icase`) and runs it with
//! `regexec`.  Its matching rules are therefore POSIX ERE leftmost-longest,
//! *not* the leftmost-first rules of a generic Rust regex crate, so we call
//! the same host C library here instead of approximating the semantics.
//!
//! **Platform boundary.**  This module is the only place where the engine
//! calls a native library, and it is deliberate: the pinned oracle platform
//! is x86_64-linux with glibc, and pdfTeX itself delegates to that regex
//! implementation.  `libc::regex_t` is the exact opaque type from the C
//! header.  `libc` (0.2.191) does not expose `regmatch_t` for linux-gnu, so
//! `RegMatch` below restates the public POSIX type (`regoff_t rm_so;
//! regoff_t rm_eo;`); it is not an opaque or guessed layout.  The
//! `REG_EXTENDED`/`REG_ICASE` values are the glibc `regex.h` constants.  The
//! wrapper owns a compiled regex through `Drop` (RAII), never runs a
//! subprocess and never exposes uninitialized storage.
//!
//! Source globals are process/C state, not WEB variables, so pdfTeX does not
//! dump them in a format.  `MatchState` is consequently held on `Vm` (never
//! serialized), and a public format load resets it to the C startup values.

use std::ffi::CString;
use std::mem::MaybeUninit;

/// `DEFAULT_SUB_MATCH_COUNT` (`utils.c:810`).
pub(crate) const DEFAULT_SUB_MATCH_COUNT: usize = 10;

// glibc `regex.h` on the pinned x86_64-linux target.
const REG_EXTENDED: libc::c_int = 1;
const REG_ICASE: libc::c_int = 2;

/// Public POSIX `regmatch_t`.  `regoff_t` comes from libc, so the field types
/// match the C ABI; the layout is fixed by POSIX (`rm_so` then `rm_eo`).
#[repr(C)]
#[derive(Clone, Copy)]
struct RegMatch {
    rm_so: libc::regoff_t,
    rm_eo: libc::regoff_t,
}

const _: () = assert!(
    std::mem::size_of::<RegMatch>() == 2 * std::mem::size_of::<libc::regoff_t>(),
    "regmatch_t must be two consecutive regoff_t fields"
);

impl RegMatch {
    fn unmatched() -> Self {
        RegMatch {
            rm_so: -1,
            rm_eo: -1,
        }
    }
}

unsafe extern "C" {
    fn regcomp(
        preg: *mut libc::regex_t,
        pattern: *const libc::c_char,
        cflags: libc::c_int,
    ) -> libc::c_int;
    fn regexec(
        preg: *const libc::regex_t,
        string: *const libc::c_char,
        nmatch: libc::size_t,
        pmatch: *mut RegMatch,
        eflags: libc::c_int,
    ) -> libc::c_int;
    fn regerror(
        errcode: libc::c_int,
        preg: *const libc::regex_t,
        errbuf: *mut libc::c_char,
        errbuf_size: libc::size_t,
    ) -> libc::size_t;
    fn regfree(preg: *mut libc::regex_t);
}

/// A compiled POSIX extended regular expression.  `regfree` runs exactly once,
/// on drop; a failed `regcomp` never produces a value (and thus never calls
/// `regfree` on storage the C library did not successfully initialize).
struct PosixRegex {
    preg: libc::regex_t,
}

impl PosixRegex {
    fn compile(pattern: &[u8], icase: bool) -> Result<PosixRegex, Vec<u8>> {
        let pattern = c_string(pattern);
        let mut preg = MaybeUninit::<libc::regex_t>::uninit();
        let flags = REG_EXTENDED | if icase { REG_ICASE } else { 0 };
        let ret = unsafe { regcomp(preg.as_mut_ptr(), pattern.as_ptr(), flags) };
        if ret != 0 {
            // `utils.c:828-836`: regerror(size), allocate, regerror(buf),
            // then `pdftex_warn("\\pdfmatch: %s", buf)`.
            return Err(regerror_message(ret));
        }
        // SAFETY: regcomp returned success and initialized `preg`.
        Ok(PosixRegex {
            preg: unsafe { preg.assume_init() },
        })
    }

    /// `regexec(&preg, str, sub_match_count, pmatch, 0)`.
    fn exec(&self, text: &[u8], nmatch: usize) -> Result<Vec<RegMatch>, ()> {
        let text = c_string(text);
        let mut matches = vec![RegMatch::unmatched(); nmatch];
        let pmatch = if nmatch == 0 {
            std::ptr::null_mut()
        } else {
            matches.as_mut_ptr()
        };
        let ret = unsafe { regexec(&self.preg, text.as_ptr(), nmatch, pmatch, 0) };
        if ret == 0 { Ok(matches) } else { Err(()) }
    }
}

impl Drop for PosixRegex {
    fn drop(&mut self) {
        // SAFETY: `preg` was initialized by a successful regcomp and is freed
        // exactly once here.
        unsafe { regfree(&mut self.preg) };
    }
}

/// `makecstring` truncation: the C string ends at the first NUL byte.  TeX
/// bytes after a NUL are still kept in `match_string` for capture output, but
/// the host regex never sees them, exactly as in the source.
fn c_string(bytes: &[u8]) -> CString {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    CString::new(&bytes[..end]).expect("prefix contains no NUL")
}

/// `regerror(ret, &preg, NULL, 0)` followed by the sized call.  The returned
/// bytes exclude the C terminator because they are printed with `%s`.
fn regerror_message(code: libc::c_int) -> Vec<u8> {
    let size = unsafe { regerror(code, std::ptr::null(), std::ptr::null_mut(), 0) };
    if size == 0 {
        return b"regex error".to_vec();
    }
    let mut buf = vec![0u8; size];
    unsafe {
        regerror(
            code,
            std::ptr::null(),
            buf.as_mut_ptr().cast::<libc::c_char>(),
            buf.len(),
        );
    }
    if buf.last() == Some(&0) {
        buf.pop();
    }
    buf
}

/// C globals `sub_match_count`, `pmatch`, `match_string`,
/// `last_match_succeeded` (`utils.c:810-813`).
#[derive(Clone)]
pub(crate) struct MatchState {
    sub_match_count: usize,
    pmatch: Vec<RegMatch>,
    match_string: Option<Vec<u8>>,
    last_match_succeeded: bool,
}

impl Default for MatchState {
    fn default() -> Self {
        MatchState {
            sub_match_count: DEFAULT_SUB_MATCH_COUNT,
            pmatch: Vec::new(),
            match_string: None,
            last_match_succeeded: false,
        }
    }
}

impl MatchState {
    /// True only for the C-global initial shape.  `\pdfmatch`/`\pdflastmatch`
    /// results are process state and are not in the structural checkpoint.
    pub(crate) fn is_pristine(&self) -> bool {
        self.sub_match_count == DEFAULT_SUB_MATCH_COUNT
            && self.pmatch.is_empty()
            && self.match_string.is_none()
            && !self.last_match_succeeded
    }

    /// `matchstrings` (`utils.c:814-857`).  Returns the expansion bytes plus,
    /// on a pattern-compile error, the warning body that the caller must emit
    /// before the `-1` result is used.
    pub(crate) fn match_strings(
        &mut self,
        pattern: &[u8],
        text: &[u8],
        subcount: i32,
        icase: bool,
    ) -> (Vec<u8>, Option<Vec<u8>>) {
        let regex = match PosixRegex::compile(pattern, icase) {
            Ok(regex) => regex,
            Err(message) => {
                let mut warning = b"\\pdfmatch: ".to_vec();
                warning.extend_from_slice(&message);
                // Source returns here without touching sub_match_count,
                // pmatch, match_string or last_match_succeeded.
                return (b"-1".to_vec(), Some(warning));
            }
        };
        let count = if subcount < 0 {
            DEFAULT_SUB_MATCH_COUNT
        } else {
            subcount as usize
        };
        self.sub_match_count = count;
        let result = regex.exec(text, count);
        let (bytes, matches) = match result {
            Ok(matches) => (b"1".to_vec(), matches),
            Err(()) => (b"0".to_vec(), vec![RegMatch::unmatched(); count]),
        };
        // `xfree(match_string); match_string = xstrdup(str);`
        self.match_string = Some(text.to_vec());
        self.last_match_succeeded = bytes == b"1";
        self.pmatch = matches;
        (bytes, None)
    }

    /// `getmatch` (`utils.c:862-906`): `"<so>-><capture>"` or `"-1->"`.
    /// Offsets and captures are raw bytes in the searched string.
    pub(crate) fn getmatch(&self, index: i32) -> Vec<u8> {
        let found = index >= 0
            && (index as usize) < self.sub_match_count
            && self.match_string.is_some()
            && self.last_match_succeeded;
        if found {
            if let Some(m) = self.pmatch.get(index as usize) {
                if m.rm_so >= 0 && m.rm_eo >= m.rm_so {
                    if let Some(text) = &self.match_string {
                        if let Some(part) = text.get(m.rm_so as usize..m.rm_eo as usize) {
                            let mut out = m.rm_so.to_string().into_bytes();
                            out.extend_from_slice(b"->");
                            out.extend_from_slice(part);
                            return out;
                        }
                    }
                }
            }
        }
        b"-1->".to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leftmost_longest_captures_and_offsets() {
        let mut state = MatchState::default();
        let (result, warning) = state.match_strings(b"a(b+)c", b"xxabbbcyy", -1, false);
        assert_eq!(result, b"1");
        assert!(warning.is_none());
        assert_eq!(state.getmatch(0), b"2->abbbc");
        assert_eq!(state.getmatch(1), b"3->bbb");
        assert_eq!(state.getmatch(2), b"-1->");
        // POSIX ERE is leftmost-longest, not leftmost-first.
        assert_eq!(state.match_strings(b"a|ab", b"ab", -1, false).0, b"1");
        assert_eq!(state.getmatch(0), b"0->ab");
    }

    #[test]
    fn icase_subcount_and_unmatched_groups() {
        let mut state = MatchState::default();
        assert_eq!(state.match_strings(b"ABC", b"xabcx", -1, true).0, b"1");
        assert_eq!(state.getmatch(0), b"1->abc");
        assert_eq!(state.match_strings(b"a", b"A", -1, false).0, b"0");
        assert_eq!(state.getmatch(0), b"-1->");
        // subcount 2 means only whole match + group 1 are retained.
        assert_eq!(state.match_strings(b"(a)((b))", b"ab", 2, false).0, b"1");
        assert_eq!(state.getmatch(1), b"0->a");
        assert_eq!(state.getmatch(2), b"-1->");
        // An optional group that did not participate.
        assert_eq!(state.match_strings(b"(a)?b", b"b", -1, false).0, b"1");
        assert_eq!(state.getmatch(0), b"0->b");
        assert_eq!(state.getmatch(1), b"-1->");
    }

    #[test]
    fn compile_error_keeps_previous_capture_state() {
        let mut state = MatchState::default();
        assert_eq!(state.match_strings(b"(x)", b"x", -1, false).0, b"1");
        assert_eq!(state.getmatch(1), b"0->x");
        let (result, warning) = state.match_strings(b"[a-", b"x", -1, false);
        assert_eq!(result, b"-1");
        let warning = warning.expect("compile error warning");
        assert!(warning.starts_with(b"\\pdfmatch: "));
        // The C statics are not reset by a failed regcomp.
        assert_eq!(state.getmatch(1), b"0->x");
    }

    #[test]
    fn byte_strings_keep_raw_offsets_and_nul_boundary() {
        let mut state = MatchState::default();
        // 0xFF is an ordinary byte in the C locale; offsets stay byte-based.
        assert_eq!(
            state
                .match_strings(b"[\xB0-\xFF]+", b"A\xE9\xFF", -1, false)
                .0,
            b"1"
        );
        assert_eq!(state.getmatch(0), b"1->\xE9\xFF");
        // makecstring stops at NUL: the pattern is empty, matching offset 0.
        assert_eq!(state.match_strings(b"\0abc", b"\0xyz", -1, false).0, b"1");
        assert_eq!(state.getmatch(0), b"0->");
    }
}

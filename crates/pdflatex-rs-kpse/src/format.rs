//! Per-format lookup rules: search-path variables, default suffixes and
//! the suffixes already recognized in a requested name.
//!
//! The table is taken from `kpsewhich --help-formats` (kpathsea 6.4.2)
//! and verified by the oracle.

use std::str::FromStr;

use crate::config;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Format {
    Tex,
    Tfm,
    Vf,
    Type1,
    Enc,
    Map,
    Fmt,
    Cnf,
    Bib,
    Bst,
    Pk,
    OpenType,
    TrueType,
    Afm,
    Base,
    Gf,
    Mf,
    Mp,
    Mft,
    Ofm,
    Ovf,
    Web2c,
}

#[derive(Debug)]
pub(crate) struct FormatSpec {
    /// Search-path variables, in kpathsea's precedence order.
    pub vars: &'static [&'static str],
    /// Suffixes appended to an unrecognized name, in order.
    pub suffixes: &'static [&'static str],
    /// Suffixes considered already present (default plus additional).
    pub known: &'static [&'static str],
    /// If true, a name without a recognized suffix is only searched with
    /// one of `suffixes` appended, never as-is.
    pub search_only_with_suffix: bool,
}

impl Format {
    pub(crate) fn spec(self) -> &'static FormatSpec {
        use Format::*;
        static TEX: FormatSpec = FormatSpec {
            vars: &["TEXINPUTS"],
            suffixes: &[".tex"],
            known: &[
                ".tex", ".sty", ".cls", ".fd", ".aux", ".bbl", ".def", ".clo", ".ldf",
            ],
            search_only_with_suffix: false,
        };
        static TFM: FormatSpec = FormatSpec {
            vars: &["TFMFONTS", "TEXFONTS"],
            suffixes: &[".tfm"],
            known: &[".tfm"],
            search_only_with_suffix: true,
        };
        static VF: FormatSpec = FormatSpec {
            vars: &["VFFONTS", "TEXFONTS"],
            suffixes: &[".vf"],
            known: &[".vf"],
            search_only_with_suffix: true,
        };
        static TYPE1: FormatSpec = FormatSpec {
            vars: &[
                "T1FONTS",
                "T1INPUTS",
                "TEXFONTS",
                "TEXPSHEADERS",
                "PSHEADERS",
            ],
            suffixes: &[".pfa", ".pfb"],
            known: &[".pfa", ".pfb"],
            search_only_with_suffix: false,
        };
        static ENC: FormatSpec = FormatSpec {
            vars: &["ENCFONTS", "TEXFONTS"],
            suffixes: &[".enc"],
            known: &[".enc"],
            search_only_with_suffix: true,
        };
        static MAP: FormatSpec = FormatSpec {
            vars: &["TEXFONTMAPS", "TEXFONTS"],
            suffixes: &[".map"],
            known: &[".map"],
            search_only_with_suffix: false,
        };
        static FMT: FormatSpec = FormatSpec {
            vars: &["TEXFORMATS", "TEXMFINI"],
            suffixes: &[".fmt"],
            known: &[".fmt"],
            search_only_with_suffix: false,
        };
        static CNF: FormatSpec = FormatSpec {
            vars: &["TEXMFCNF"],
            suffixes: &[".cnf"],
            known: &[".cnf"],
            search_only_with_suffix: false,
        };
        static BIB: FormatSpec = FormatSpec {
            vars: &["BIBINPUTS", "TEXBIB"],
            suffixes: &[".bib"],
            known: &[".bib"],
            search_only_with_suffix: true,
        };
        static BST: FormatSpec = FormatSpec {
            vars: &["BSTINPUTS"],
            suffixes: &[".bst"],
            known: &[".bst"],
            search_only_with_suffix: false,
        };
        static PK: FormatSpec = FormatSpec {
            vars: &["PKFONTS", "TEXPKS", "GLYPHFONTS", "TEXFONTS"],
            suffixes: &["pk"],
            known: &["pk"],
            search_only_with_suffix: true,
        };
        static OPENTYPE: FormatSpec = FormatSpec {
            vars: &["OPENTYPEFONTS", "TEXFONTS"],
            suffixes: &[".otf", ".OTF"],
            known: &[".otf", ".OTF"],
            search_only_with_suffix: true,
        };
        static TRUETYPE: FormatSpec = FormatSpec {
            vars: &["TTFONTS", "TEXFONTS"],
            suffixes: &[".ttf", ".ttc", ".TTF", ".TTC", ".dfont"],
            known: &[".ttf", ".ttc", ".TTF", ".TTC", ".dfont"],
            search_only_with_suffix: false,
        };
        static AFM: FormatSpec = FormatSpec {
            vars: &["AFMFONTS", "TEXFONTS"],
            suffixes: &[".afm"],
            known: &[".afm"],
            search_only_with_suffix: false,
        };
        static BASE: FormatSpec = FormatSpec {
            vars: &["MFBASES", "TEXMFINI"],
            suffixes: &[".base"],
            known: &[".base"],
            search_only_with_suffix: false,
        };
        static GF: FormatSpec = FormatSpec {
            vars: &["GFFONTS", "GLYPHFONTS", "TEXFONTS"],
            suffixes: &["gf"],
            known: &["gf"],
            search_only_with_suffix: true,
        };
        static MF: FormatSpec = FormatSpec {
            vars: &["MFINPUTS"],
            suffixes: &[".mf"],
            known: &[".mf"],
            search_only_with_suffix: false,
        };
        static MP: FormatSpec = FormatSpec {
            vars: &["MPINPUTS"],
            suffixes: &[".mp"],
            known: &[".mp"],
            search_only_with_suffix: false,
        };
        static MFT: FormatSpec = FormatSpec {
            vars: &["MFTINPUTS"],
            suffixes: &[".mft"],
            known: &[".mft"],
            search_only_with_suffix: false,
        };
        static OFM: FormatSpec = FormatSpec {
            vars: &["OFMFONTS", "TEXFONTS"],
            suffixes: &[".ofm", ".tfm"],
            known: &[".ofm", ".tfm"],
            search_only_with_suffix: true,
        };
        static OVF: FormatSpec = FormatSpec {
            vars: &["OVFFONTS", "TEXFONTS"],
            suffixes: &[".ovf", ".vf"],
            known: &[".ovf", ".vf"],
            search_only_with_suffix: true,
        };
        static WEB2C: FormatSpec = FormatSpec {
            vars: &["WEB2C"],
            suffixes: &[".tcx"],
            known: &[".tcx"],
            search_only_with_suffix: false,
        };
        match self {
            Tex => &TEX,
            Tfm => &TFM,
            Vf => &VF,
            Type1 => &TYPE1,
            Enc => &ENC,
            Map => &MAP,
            Fmt => &FMT,
            Cnf => &CNF,
            Bib => &BIB,
            Bst => &BST,
            Pk => &PK,
            OpenType => &OPENTYPE,
            TrueType => &TRUETYPE,
            Afm => &AFM,
            Base => &BASE,
            Gf => &GF,
            Mf => &MF,
            Mp => &MP,
            Mft => &MFT,
            Ofm => &OFM,
            Ovf => &OVF,
            Web2c => &WEB2C,
        }
    }

    /// The compile-time default search path for this format, if kpathsea
    /// has one (the primary variable's default).
    pub(crate) fn default_path(self) -> Option<&'static str> {
        config::compile_default(self.spec().vars[0])
    }

    /// Format suffixes in source search order.  Used by byte-preserving
    /// local lookup, which cannot route non-UTF-8 names through
    /// [`Kpse::find`]'s lossy string variants.
    pub fn suffixes(self) -> &'static [&'static str] {
        self.spec().suffixes
    }

    /// Whether a name is only searched with a format suffix.
    pub fn search_only_with_suffix(self) -> bool {
        self.spec().search_only_with_suffix
    }

    /// Candidate filename spellings in search order.
    pub(crate) fn variants(self, name: &str, try_std_extension_first: bool) -> Vec<String> {
        let spec = self.spec();
        let suffix = suffix_of(name);
        let known = match suffix {
            Some(suffix) => spec.known.contains(&suffix),
            None => spec
                .suffixes
                .iter()
                .any(|s| !s.starts_with('.') && name.ends_with(s)),
        };
        if known {
            return vec![name.to_string()];
        }

        let mut suffixed: Vec<String> =
            spec.suffixes.iter().map(|s| format!("{name}{s}")).collect();
        if spec.search_only_with_suffix {
            return suffixed;
        }
        if suffix.is_none() || try_std_extension_first {
            suffixed.push(name.to_string());
        } else {
            suffixed.insert(0, name.to_string());
        }
        suffixed
    }
}

fn suffix_of(name: &str) -> Option<&str> {
    let base = name.rsplit('/').next().unwrap_or(name);
    let dot = base.rfind('.')?;
    if dot == 0 { None } else { Some(&base[dot..]) }
}

impl FromStr for Format {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        use Format::*;
        Ok(match s {
            "tex" => Tex,
            "tfm" => Tfm,
            "vf" => Vf,
            "type1" => Type1,
            "enc" => Enc,
            "map" => Map,
            "fmt" => Fmt,
            "cnf" => Cnf,
            "bib" => Bib,
            "bst" => Bst,
            "pk" => Pk,
            "opentype" => OpenType,
            "truetype" => TrueType,
            "afm" => Afm,
            "base" => Base,
            "gf" => Gf,
            "mf" => Mf,
            "mp" => Mp,
            "mft" => Mft,
            "ofm" => Ofm,
            "ovf" => Ovf,
            "web2c" => Web2c,
            _ => return Err(()),
        })
    }
}

impl std::fmt::Display for Format {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Format::Tex => "tex",
            Format::Tfm => "tfm",
            Format::Vf => "vf",
            Format::Type1 => "type1",
            Format::Enc => "enc",
            Format::Map => "map",
            Format::Fmt => "fmt",
            Format::Cnf => "cnf",
            Format::Bib => "bib",
            Format::Bst => "bst",
            Format::Pk => "pk",
            Format::OpenType => "opentype",
            Format::TrueType => "truetype",
            Format::Afm => "afm",
            Format::Base => "base",
            Format::Gf => "gf",
            Format::Mf => "mf",
            Format::Mp => "mp",
            Format::Mft => "mft",
            Format::Ofm => "ofm",
            Format::Ovf => "ovf",
            Format::Web2c => "web2c",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(f: Format, n: &str) -> Vec<String> {
        f.variants(n, true)
    }

    #[test]
    fn tex_suffix_rules_match_kpsewhich() {
        assert_eq!(v(Format::Tex, "foo"), ["foo.tex", "foo"]);
        assert_eq!(v(Format::Tex, "foo.bar"), ["foo.bar.tex", "foo.bar"]);
        assert_eq!(v(Format::Tex, "bar.sty"), ["bar.sty"]);
        assert_eq!(v(Format::Tex, "qux.ltx"), ["qux.ltx.tex", "qux.ltx"]);
        assert_eq!(v(Format::Tex, "foo."), ["foo..tex", "foo."]);
        assert_eq!(v(Format::Tex, ".hidden"), [".hidden.tex", ".hidden"]);
    }

    #[test]
    fn suffixed_only_formats() {
        assert_eq!(v(Format::Enc, "a"), ["a.enc"]);
        assert_eq!(v(Format::Enc, "a.zzz"), ["a.zzz.enc"]);
        assert_eq!(v(Format::Tfm, "a"), ["a.tfm"]);
        assert_eq!(v(Format::Tfm, "a.tfm"), ["a.tfm"]);
        assert_eq!(v(Format::Tfm, "a.pfa"), ["a.pfa.tfm"]);
        assert_eq!(v(Format::Bib, "a"), ["a.bib"]);
    }

    #[test]
    fn type1_and_as_is_formats() {
        assert_eq!(v(Format::Type1, "a"), ["a.pfa", "a.pfb", "a"]);
        assert_eq!(v(Format::Type1, "a.pfa"), ["a.pfa"]);
        assert_eq!(
            v(Format::Type1, "a.tfm"),
            ["a.tfm.pfa", "a.tfm.pfb", "a.tfm"]
        );
        assert_eq!(v(Format::Bst, "a"), ["a.bst", "a"]);
        assert_eq!(v(Format::Map, "a.zzz"), ["a.zzz.map", "a.zzz"]);
    }

    #[test]
    fn try_std_extension_first_false_reorders_unknown_suffixes() {
        assert_eq!(
            Format::Tex.variants("foo.bar", false),
            ["foo.bar", "foo.bar.tex"]
        );
    }
}

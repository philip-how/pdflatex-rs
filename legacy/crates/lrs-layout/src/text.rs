use lrs_tex::FontFamily;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    Serif,
    Sans,
    Mono,
}

impl From<FontFamily> for Family {
    fn from(value: FontFamily) -> Self {
        match value {
            FontFamily::Serif => Family::Serif,
            FontFamily::Sans => Family::Sans,
            FontFamily::Mono => Family::Mono,
        }
    }
}

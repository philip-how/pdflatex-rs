/// Points (1/72.27 inch) are the internal unit.  PDF uses big points, which
/// differ by the traditional TeX factor 72/72.27.
pub type Pt = f64;

pub const TEX_PT_PER_BP: f64 = 72.27 / 72.0;

pub fn to_bp(pt: Pt) -> f64 {
    pt / TEX_PT_PER_BP
}

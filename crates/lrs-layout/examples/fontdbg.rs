use lrs_layout::font::FontBook;
fn main() {
    let fonts=FontBook::load_builtin();
    let mf=fonts.fonts.last().unwrap();
    println!("name {} upem {}",mf.name,mf.upem);
    for ch in ['∑','√','∫'] {
        let gid=mf.glyph_index(ch).unwrap();
        println!("{ch} gid {gid} metrics {:?}",mf.metrics(gid,10.0));
        for target in [10.0,12.5,20.0,40.0,80.0] {
            println!("  target {target} variant {:?}", mf.math_variant_vertical(gid,target,10.0));
        }
    }
    let face=mf.face();
    let table=face.tables().math.unwrap();
    let variants=table.variants.unwrap();
    let gid=ttf_parser::GlyphId(mf.glyph_index('∑').unwrap());
    let construction=variants.vertical_constructions.get(gid).unwrap();
    for v in construction.variants { println!("sum variant {:?} adv {}",v.variant_glyph,v.advance_measurement); }
}

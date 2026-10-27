use lrs_layout::font::FontBook;
use lrs_layout::hyphen::Hyphenator;
use lrs_layout::layout::{DocumentLayouter, LayoutConfig};
use lrs_tex::{parse, ParseOptions};
fn main(){
 let src=std::fs::read_to_string("examples/hello.tex").unwrap();
 let (doc,_)=parse(&src,ParseOptions::default());
 let fonts=FontBook::load_builtin(); let hyph=Hyphenator::english();
 let mut l=DocumentLayouter::new(&fonts,&hyph,LayoutConfig::default());
 let out=l.layout(&doc);
 for p in &out.pages { for it in &p.items { if let lrs_layout::Item::GlyphRun{font,size,x,y,glyphs,..}=it {
   if *size>15.0 || glyphs.iter().any(|g| g.gid==0x0C05) {
     println!("font={:?} size={} x={} y={} gids={:?}",font,size,x,y,glyphs.iter().map(|g|g.gid).collect::<Vec<_>>());
   }
 }}}
}

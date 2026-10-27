use lrs_layout::font::FontBook;
use lrs_layout::hyphen::Hyphenator;
use lrs_layout::image::ImageStore;
use lrs_layout::paragraph::{ParagraphConfig, ParagraphLayouter};
use lrs_tex::{Block, ParseOptions, parse};
fn main() {
    let src = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let (doc, _) = parse(&src, ParseOptions::default());
    let fonts = FontBook::load_builtin();
    let hyph = Hyphenator::english();
    let images = ImageStore::default();
    let l = ParagraphLayouter::new(&fonts, &hyph, &images);
    for b in &doc.blocks {
        if let Block::Paragraph(p) = b {
            let layout = l.layout(&p.inlines, &ParagraphConfig::default());
            println!("paragraph: {} lines", layout.lines.len());
            for (i, line) in layout.lines.iter().enumerate() {
                println!(
                    "  {i}: w={:.2} natural={:.2} h={:.2} d={:.2} bad={:.1}",
                    line.width, line.natural_width, line.height, line.depth, line.badness
                );
            }
        }
    }
}

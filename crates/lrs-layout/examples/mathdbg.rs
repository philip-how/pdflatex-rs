use lrs_layout::font::FontBook;
use lrs_layout::mathlayout::{layout_expr, MathEnv};
use lrs_tex::{parse, Block, Inline, MathStyle, ParseOptions};
fn main() {
    let src = r"\documentclass{article}\begin{document}$\sqrt{\pi}$ and $\frac{\sqrt{\pi}}{2}$ and $x$\end{document}";
    let (doc, _) = parse(src, ParseOptions::default());
    let fonts = FontBook::load_builtin();
    for b in &doc.blocks {
        if let Block::Paragraph(p) = b {
            for i in &p.inlines {
                if let Inline::Math(e) = i {
                    let hb = layout_expr(&fonts, e, MathEnv { size: 10.0, style: MathStyle::Text, display: false });
                    println!("expr width={} height={} depth={} items={}", hb.width, hb.height, hb.depth, hb.items.len());
                }
            }
        }
    }
}

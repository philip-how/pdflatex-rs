use lrs_layout::font::FontBook;
use lrs_layout::hyphen::Hyphenator;
use lrs_layout::image::ImageStore;
use lrs_layout::mathlayout::{MathEnv, layout_expr};
use lrs_layout::paragraph::{ParagraphConfig, ParagraphLayouter};
use lrs_tex::{Block, Inline, MathStyle, ParseOptions, parse};

#[test]
fn lays_out_a_paragraph() {
    let src = r"\documentclass{article}\begin{document}
The quick brown fox jumps over the lazy dog, and hyphenation makes justified
text look considerably better than a greedy algorithm ever could. This is a
second sentence with some mathematics $x^2+y^2=z^2$ mixed in.
\end{document}";
    let (doc, diags) = parse(src, ParseOptions::default());
    assert!(!diags.has_errors(), "{diags}");
    let p = doc
        .blocks
        .iter()
        .find_map(|b| match b {
            Block::Paragraph(p) => Some(p),
            _ => None,
        })
        .unwrap();
    let fonts = FontBook::load_builtin();
    let hyph = Hyphenator::english();
    let images = ImageStore::default();
    let layouter = ParagraphLayouter::new(&fonts, &hyph, &images);
    let layout = layouter.layout(&p.inlines, &ParagraphConfig::default());
    eprintln!(
        "lines={} height={} depth={} badness={}",
        layout.lines.len(),
        layout.height,
        layout.depth,
        layout.badness
    );
    for (i, l) in layout.lines.iter().enumerate() {
        eprintln!(
            "{i}: width={:.2} natural={:.2} h={:.2} d={:.2} bad={:.1}",
            l.width, l.natural_width, l.height, l.depth, l.badness
        );
    }
    assert!(layout.lines.len() >= 3);
    assert!(layout.lines.iter().all(|l| l.width <= 345.5));
}

#[test]
fn lays_out_math() {
    let src = r"\documentclass{article}\begin{document}$\frac{a^2+b^2}{c^2}+\sqrt[3]{x_1}-\sum_{i=1}^{n} i$\end{document}";
    let (doc, diags) = parse(src, ParseOptions::default());
    assert!(!diags.has_errors(), "{diags}");
    let p = doc
        .blocks
        .iter()
        .find_map(|b| match b {
            Block::Paragraph(p) => Some(p),
            _ => None,
        })
        .unwrap();
    let expr = match p
        .inlines
        .iter()
        .find(|i| matches!(i, Inline::Math(_)))
        .unwrap()
    {
        Inline::Math(e) => e,
        _ => unreachable!(),
    };
    let fonts = FontBook::load_builtin();
    let hb = layout_expr(
        &fonts,
        expr,
        MathEnv {
            size: 10.0,
            style: MathStyle::Display,
            display: true,
        },
    );
    eprintln!(
        "math width={} height={} depth={} items={}",
        hb.width,
        hb.height,
        hb.depth,
        hb.items.len()
    );
    assert!(hb.width > 20.0);
    assert!(hb.height > 5.0);
}

#[test]
fn breaks_loose_paragraphs_with_emergency_pass() {
    // A long paragraph whose first line is loose rather than overfull used to
    // collapse into a single off-page line because the emergency pass kept
    // the normal tolerance.  TeX retries at \tolerance=10000; so must we.
    let body = "word word $x^2+y_1=z^2$ word ".repeat(8);
    let src = format!("\\documentclass{{article}}\\begin{{document}}\n{body}\n\\end{{document}}");
    let (doc, diags) = parse(&src, ParseOptions::default());
    assert!(!diags.has_errors(), "{diags}");
    let p = doc
        .blocks
        .iter()
        .find_map(|b| match b {
            Block::Paragraph(p) => Some(p),
            _ => None,
        })
        .unwrap();
    let fonts = FontBook::load_builtin();
    let hyph = Hyphenator::english();
    let images = ImageStore::default();
    let layouter = ParagraphLayouter::new(&fonts, &hyph, &images);
    let layout = layouter.layout(&p.inlines, &ParagraphConfig::default());
    assert!(
        layout.lines.len() >= 3,
        "expected several lines, got {}",
        layout.lines.len()
    );
    assert!(
        layout.lines.iter().all(|l| l.width < 400.0),
        "line collapsed past the measure: {:?}",
        layout.lines.iter().map(|l| l.width).collect::<Vec<_>>()
    );
}

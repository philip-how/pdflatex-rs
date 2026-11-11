use lrs_tex::{Block, ParseOptions, parse};
fn main() {
    let src = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let (doc, diags) = parse(&src, ParseOptions::default());
    println!(
        "class={:?} opts={:?} labels={:?}",
        doc.meta.class, doc.meta.class_options, doc.labels
    );
    println!("diags:\n{diags}");
    fn dump(bs: &[Block], indent: usize) {
        for b in bs {
            let pad = " ".repeat(indent);
            match b {
                Block::Paragraph(p) => {
                    println!(
                        "{pad}Paragraph(indent={}, align={:?}, {} inlines)",
                        p.indent,
                        p.align,
                        p.inlines.len()
                    );
                    for i in &p.inlines {
                        println!("{pad}  {i:?}");
                    }
                }
                Block::Heading(h) => println!(
                    "{pad}Heading(level={}, num={:?}, {:?})",
                    h.level, h.number, h.title
                ),
                Block::DisplayMath(d) => println!(
                    "{pad}DisplayMath({}, {} rows, {:?})",
                    d.env,
                    d.rows.len(),
                    d.rows
                        .iter()
                        .map(|r| (&r.number, &r.tag))
                        .collect::<Vec<_>>()
                ),
                Block::List(l) => {
                    println!("{pad}List({:?}, {} items)", l.kind, l.items.len());
                    for i in &l.items {
                        println!("{pad} item label={:?}", i.label);
                        dump(&i.blocks, indent + 2);
                    }
                }
                Block::Quote(v) => {
                    println!("{pad}Quote");
                    dump(v, indent + 2);
                }
                Block::Abstract(v) => {
                    println!("{pad}Abstract");
                    dump(v, indent + 2);
                }
                Block::Aligned { blocks, align } => {
                    println!("{pad}Aligned({align:?})");
                    dump(blocks, indent + 2);
                }
                Block::TableGroup(ts) => {
                    println!("{pad}TableGroup({} tables)", ts.len());
                    for t in ts {
                        println!("{pad} table cols={} rows={}", t.columns.len(), t.rows.len());
                    }
                }
                Block::Table(t) => println!(
                    "{pad}Table(cols={}, rows={}, caption={:?}, num={:?})",
                    t.columns.len(),
                    t.rows.len(),
                    t.caption,
                    t.number
                ),
                Block::Figure(f) => {
                    println!(
                        "{pad}Figure(caption={:?}, num={:?}, {} blocks)",
                        f.caption,
                        f.number,
                        f.content.len()
                    );
                    dump(&f.content, indent + 2);
                }
                Block::Theorem(t) => {
                    println!(
                        "{pad}Theorem({}, num={:?}, title={:?})",
                        t.kind, t.number, t.title
                    );
                    dump(&t.body, indent + 2);
                }
                Block::Verbatim { text, .. } => println!("{pad}Verbatim({} bytes)", text.len()),
                Block::Title { .. } => println!("{pad}Title"),
                Block::Cover { id, journal } => {
                    println!("{pad}Cover(id={id:?}, journal={journal:?})")
                }
                Block::TableOfContents => println!("{pad}TOC"),
                Block::Bibliography {
                    entries,
                    itemsep,
                    ragged,
                } => {
                    println!(
                        "{pad}Bibliography({} entries, itemsep={itemsep:?}, ragged={ragged})",
                        entries.len()
                    );
                    for e in entries.iter().take(6) {
                        println!(
                            "{pad}  key={} label={:?} body={} blocks",
                            e.key,
                            e.label,
                            e.body.len()
                        );
                        dump(&e.body, indent + 4);
                    }
                }
                Block::Rule { .. } => println!("{pad}Rule"),
                Block::VSpace(_) => println!("{pad}VSpace"),
                Block::PageBreak { .. } => println!("{pad}PageBreak"),
                Block::SetColumns { columns, .. } => println!("{pad}SetColumns({columns})"),
                Block::PageNumbering { .. } => println!("{pad}PageNumbering"),
                Block::IncludePdf { path, .. } => println!("{pad}IncludePdf({path})"),
                Block::Anchor(k) => println!("{pad}Anchor({k})"),
                Block::Picture {
                    width,
                    height,
                    items,
                    ..
                } => println!("{pad}Picture({width:?},{height:?},{} items)", items.len()),
                Block::Subfigure { blocks, .. } => {
                    println!("{pad}Subfigure");
                    dump(blocks, indent + 2);
                }
                Block::MiniPage { blocks, .. } => {
                    println!("{pad}MiniPage");
                    dump(blocks, indent + 2);
                }
                Block::Row { blocks, .. } => {
                    println!("{pad}Row");
                    dump(blocks, indent + 2);
                }
            }
        }
    }
    dump(&doc.blocks, 0);
    println!("footnotes={}", doc.footnotes.len());
}

fn main() {
    let h = lrs_layout::hyphen::Hyphenator::english();
    for w in [
        "Representations",
        "Unlike",
        "recent",
        "language",
        "representation",
    ] {
        println!("{w}: {:?}", h.hyphenate(w));
    }
}

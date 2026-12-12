use std::path::PathBuf;

pub(super) fn format_path(variable: &str) -> Option<PathBuf> {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .or_else(|| {
            let home = PathBuf::from(std::env::var_os("HOME")?);
            Some(home.join(".cache/latex-rs-build-tmp/schema34/pdflatex.lfmt"))
        })
        .filter(|path| path.is_file())
}

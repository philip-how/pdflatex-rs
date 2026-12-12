#[path = "format_path.rs"]
mod format_path;

pub(super) fn path() -> String {
    format_path::format_path("LRS_REAL_FORMAT")
        .expect("set LRS_REAL_FORMAT or build the schema-34 format as shown in README.md")
        .into_os_string()
        .into_string()
        .expect("real format test path must be UTF-8")
}

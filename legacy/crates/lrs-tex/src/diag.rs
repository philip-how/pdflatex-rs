use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Note,
    Warning,
    Error,
}

#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub severity: Severity,
    pub message: String,
    pub line: u32,
    pub column: u32,
}

#[derive(Default, Clone, Debug)]
pub struct Diagnostics {
    items: Vec<Diagnostic>,
}

impl Diagnostics {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn error(&mut self, line: u32, column: u32, message: impl Into<String>) {
        self.items.push(Diagnostic {
            severity: Severity::Error,
            message: message.into(),
            line,
            column,
        });
    }
    pub fn warning(&mut self, line: u32, column: u32, message: impl Into<String>) {
        self.items.push(Diagnostic {
            severity: Severity::Warning,
            message: message.into(),
            line,
            column,
        });
    }
    pub fn note(&mut self, line: u32, column: u32, message: impl Into<String>) {
        self.items.push(Diagnostic {
            severity: Severity::Note,
            message: message.into(),
            line,
            column,
        });
    }
    pub fn has_errors(&self) -> bool {
        self.items.iter().any(|d| d.severity == Severity::Error)
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    pub fn iter(&self) -> impl Iterator<Item = &Diagnostic> {
        self.items.iter()
    }
    pub fn into_vec(self) -> Vec<Diagnostic> {
        self.items
    }
    pub fn extend(&mut self, other: Diagnostics) {
        self.items.extend(other.items);
    }

    /// Format diagnostics with source context.  Lines are 1-based.
    pub fn render(&self, source: &str, file: &str) -> String {
        let lines: Vec<&str> = source.lines().collect();
        let mut out = String::new();
        for d in &self.items {
            let level = match d.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
                Severity::Note => "note",
            };
            out.push_str(&format!(
                "{}:{}:{}: {}: {}\n",
                file, d.line, d.column, level, d.message
            ));
            if let Some(line) = lines.get(d.line.saturating_sub(1) as usize) {
                let trimmed = line.trim_end();
                out.push_str(trimmed);
                out.push('\n');
                let col = d.column.max(1) as usize;
                if col <= trimmed.len() + 1 {
                    out.push_str(&" ".repeat(col - 1));
                    out.push('^');
                    out.push('\n');
                }
            }
        }
        out
    }
}

impl fmt::Display for Diagnostics {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for d in &self.items {
            writeln!(f, "{}:{}: {}", d.line, d.column, d.message)?;
        }
        Ok(())
    }
}

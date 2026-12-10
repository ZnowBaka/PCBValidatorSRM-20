use crate::board::zip_reader::read_zip;
use gerber_parser::GerberDoc;
use std::io::BufReader;

const ZIP_PATTERNS: &[&str] = &[
    ".gbr", ".gtl", ".gbl", ".gts", ".gbs", ".gto", ".gbo", ".gm1", ".gko", ".gml",
];

#[derive(Default)]
pub struct LoadReport {
    pub layers: Vec<String>,
    pub messages: Vec<String>,
}

/// Some exporters write the whole file on one line, which gerber_parser silently reads as
/// "no commands". Put every `*`-terminated command on its own line again.
fn normalize_line_breaks(bytes: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(bytes);
    let mut out = String::with_capacity(text.len() + text.len() / 8);
    let mut in_ext = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                out.push('\n');
                if matches!(chars.peek(), Some('\n')) {
                    chars.next();
                }
            }
            '%' if !in_ext => {
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push('\n');
                }
                out.push('%');
                in_ext = true;
            }
            '%' => {
                out.push('%');
                in_ext = false;
                if !matches!(chars.peek(), Some('\n') | Some('\r') | None) {
                    out.push('\n');
                }
            }
            '*' if !in_ext => {
                out.push('*');
                if !matches!(chars.peek(), Some('\n') | Some('\r') | Some('%') | None) {
                    out.push('\n');
                }
            }
            _ => out.push(c),
        }
    }
    out.into_bytes()
}
pub fn grb_parse(zip_path: String) -> anyhow::Result<Vec<(String, GerberDoc)>> {
    let mut docs = Vec::new();
    read_zip(&zip_path, &ZIP_PATTERNS, |name, bytes| {
        let cleaned = normalize_line_breaks(&bytes);
        let reader = BufReader::new(cleaned.as_slice());
        match gerber_parser::parse(reader) {
            Ok(doc) => docs.push((name, doc)),
            Err((_partial_doc, e)) => {
                eprintln!("failed to parse {name}: {e:?}");
            }
        }
    })?;
    Ok(docs)
}

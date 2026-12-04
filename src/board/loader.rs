use anyhow::anyhow;
use gerber_parser::GerberDoc;
use std::collections::HashMap;
use std::io::{BufReader};

use crate::board::zip_reader::read_zip;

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

pub fn grb_parse(zip_path: String) -> anyhow::Result<Vec<GerberDoc>> {
    let file_names: Vec<&str> = vec![
        "copper_top.gbr",
        "soldermask_top.gbr",
        "silkscreen_top.gbr",
        "profile.gbr",
    ];

    let _some_input = String::from(zip_path);
    let mut gerber_files = HashMap::new();
    let mut docs = Vec::new();
    read_zip(&_some_input, &file_names, |name, bytes| {
        gerber_files.insert(name, bytes);
    })?;

    for (name, bytes) in &gerber_files {
        let reader = BufReader::new(bytes.as_slice());
        let doc = gerber_parser::parse(reader)
            .map_err(|(_partial_doc, e)| anyhow!("failed to parse: {name} : {:?}", e))?;

        docs.push(doc);
    }
    Ok(docs)
}

#[cfg(test)]
mod tests {
    use super::{normalize_line_breaks, parse_layer};

    const SIMPLE: &str =
        "%FSLAX24Y24*%\n%MOMM*%\n%ADD10C,0.5*%\nD10*\nX0Y0D02*\nX100000Y0D01*\nM02*\n";

    #[test]
    fn normal_file_loads() {
        assert!(parse_layer("a.gbr", SIMPLE.as_bytes().to_vec()).is_ok());
    }

    #[test]
    fn single_line_file_loads_via_fallback() {
        let one_line = SIMPLE.replace('\n', "");
        assert!(parse_layer("a.gbr", one_line.into_bytes()).is_ok());
    }

    #[test]
    fn line_break_normalization_collapses_crlf() {
        let normalized = normalize_line_breaks(b"%MOMM*%\r\nD10*\r\n");
        assert_eq!(normalized, b"%MOMM*%\nD10*\n");
    }

    #[test]
    fn empty_buffer_reports_zero_bytes() {
        let error = parse_layer("a.gbr", Vec::new()).err().unwrap();
        assert!(error.contains("0 bytes"), "{error}");
    }
}

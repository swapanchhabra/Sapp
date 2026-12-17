//! Source files: UTF-8 check, BOM removal, NFC normalization and a map from
//! normalized byte offsets back to original line/column (SPEC §2.1).

use sapp_diag::{Code, Diagnostic, Location, SourceView, Span};
use unicode_normalization::{is_nfc_quick, IsNormalized, UnicodeNormalization};
use unicode_segmentation::UnicodeSegmentation;

/// A region whose normalized text differs from the original.
#[derive(Debug, Clone, Copy)]
struct Change {
    norm_start: usize,
    norm_end: usize,
    orig_start: usize,
    orig_end: usize,
}

/// A loaded, normalized source file.
#[derive(Debug, Clone)]
pub struct SourceFile {
    name: String,
    /// Original text, BOM removed (invalid UTF-8 replaced by U+FFFD).
    original: String,
    /// NFC text the lexer reads.
    text: String,
    /// Sorted, non-overlapping changed regions.
    changes: Vec<Change>,
    /// Byte offset of each line start in `original`.
    line_starts: Vec<usize>,
    /// Where the file is on disk, when its display name is not a path.
    origin: Option<std::path::PathBuf>,
}

/// The file was not valid UTF-8 (E0007). `file` holds a lossy copy so the
/// diagnostic can still be rendered.
#[derive(Debug, Clone)]
pub struct InvalidUtf8 {
    /// Lossy copy of the file.
    pub file: SourceFile,
    /// The E0007 diagnostic, pointing at the first bad byte.
    pub diagnostic: Diagnostic,
}

impl SourceFile {
    /// Loads a file from raw bytes.
    pub fn from_bytes(
        name: impl Into<String>,
        bytes: &[u8],
    ) -> Result<SourceFile, Box<InvalidUtf8>> {
        let name = name.into();
        match std::str::from_utf8(bytes) {
            Ok(text) => Ok(SourceFile::new(name, text)),
            Err(e) => {
                let lossy = String::from_utf8_lossy(bytes);
                let file = SourceFile::new(name, &lossy);
                // Offsets up to the error are unchanged by the lossy decode.
                let bom = usize::from(lossy.starts_with('\u{FEFF}')) * 3;
                let bad = e.valid_up_to().saturating_sub(bom);
                let norm = file.to_normalized(bad);
                let diagnostic = Diagnostic::new(Code::E0007).at(Span::new(norm, norm + 3));
                Err(Box::new(InvalidUtf8 { file, diagnostic }))
            }
        }
    }

    /// Builds a source file from text.
    pub fn new(name: impl Into<String>, text: &str) -> SourceFile {
        let original = text.strip_prefix('\u{FEFF}').unwrap_or(text).to_owned();
        let (text, changes) = normalize(&original);
        let mut line_starts = vec![0];
        line_starts.extend(original.match_indices('\n').map(|(i, _)| i + 1));
        SourceFile {
            name: name.into(),
            original,
            text,
            changes,
            line_starts,
            origin: None,
        }
    }

    /// Records where the file is on disk (used to find modules it imports).
    pub fn with_origin(mut self, path: impl Into<std::path::PathBuf>) -> SourceFile {
        self.origin = Some(path.into());
        self
    }

    /// The folder modules imported by this file are searched in first.
    pub fn dir(&self) -> std::path::PathBuf {
        let p = match &self.origin {
            Some(o) => o.clone(),
            None => std::path::PathBuf::from(&self.name),
        };
        p.parent().map(|d| d.to_path_buf()).unwrap_or_default()
    }

    /// The NFC-normalized text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The original text (BOM removed).
    pub fn original(&self) -> &str {
        &self.original
    }

    /// File name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Maps a normalized byte offset to an original byte offset. An offset
    /// inside a changed region maps to the region's start.
    pub fn to_original(&self, offset: usize) -> usize {
        let idx = self.changes.partition_point(|c| c.norm_start <= offset);
        let orig = match idx.checked_sub(1).and_then(|i| self.changes.get(i)) {
            None => offset,
            Some(c) if offset < c.norm_end => c.orig_start,
            Some(c) => c.orig_end + (offset - c.norm_end),
        };
        floor_char_boundary(&self.original, orig)
    }

    /// Exclusive end: an offset inside a changed region maps to its end.
    fn to_original_end(&self, offset: usize) -> usize {
        let idx = self.changes.partition_point(|c| c.norm_start < offset);
        let orig = match idx.checked_sub(1).and_then(|i| self.changes.get(i)) {
            None => offset,
            Some(c) if offset <= c.norm_end => c.orig_end,
            Some(c) => c.orig_end + (offset - c.norm_end),
        };
        floor_char_boundary(&self.original, orig)
    }

    /// Maps an original byte offset to a normalized one (inverse of
    /// [`SourceFile::to_original`] outside changed regions).
    pub fn to_normalized(&self, orig: usize) -> usize {
        let idx = self.changes.partition_point(|c| c.orig_start <= orig);
        let norm = match idx.checked_sub(1).and_then(|i| self.changes.get(i)) {
            None => orig,
            Some(c) if orig < c.orig_end => c.norm_start,
            Some(c) => c.norm_end + (orig - c.orig_end),
        };
        floor_char_boundary(&self.text, norm)
    }

    /// Line and grapheme column of a normalized offset.
    pub fn location(&self, offset: usize) -> Location {
        self.location_original(self.to_original(offset), false)
    }

    fn location_original(&self, orig: usize, exclusive_end: bool) -> Location {
        let line_idx = self.line_starts.partition_point(|&s| s <= orig).max(1) - 1;
        let start = self.line_starts.get(line_idx).copied().unwrap_or(0);
        let line = self.line_slice(line_idx);
        let rel = orig.saturating_sub(start);
        let mut column = 1;
        for (i, g) in line.grapheme_indices(true) {
            let covered = if exclusive_end {
                i < rel
            } else {
                i + g.len() <= rel
            };
            if covered {
                column += 1;
            }
        }
        Location {
            line: line_idx + 1,
            column,
        }
    }

    /// Original text of a 0-based line, without its line ending.
    fn line_slice(&self, idx: usize) -> &str {
        let start = self.line_starts.get(idx).copied().unwrap_or(0);
        let end = self
            .line_starts
            .get(idx + 1)
            .map(|&e| e - 1)
            .unwrap_or(self.original.len());
        let line = self.original.get(start..end).unwrap_or_default();
        line.strip_suffix('\r').unwrap_or(line)
    }

    /// 1-based line number of a normalized offset (cheap: no column).
    pub fn line_of(&self, offset: usize) -> usize {
        let orig = self.to_original(offset);
        self.line_starts.partition_point(|&s| s <= orig).max(1)
    }

    /// 0-based line and UTF-16 column of a normalized offset (editor
    /// protocols such as LSP count columns this way).
    pub fn utf16_position(&self, offset: usize) -> (usize, usize) {
        let orig = self.to_original(offset);
        let idx = self.line_starts.partition_point(|&s| s <= orig).max(1) - 1;
        let start = self.line_starts.get(idx).copied().unwrap_or(0);
        let col = self
            .original
            .get(start..orig)
            .map(|t| t.encode_utf16().count())
            .unwrap_or(0);
        (idx, col)
    }

    /// Normalized offset of a 0-based line and UTF-16 column.
    pub fn offset_of_utf16(&self, line: usize, col: usize) -> usize {
        let start = self
            .line_starts
            .get(line)
            .copied()
            .unwrap_or(self.original.len());
        let text = self.line_slice(line);
        let mut units = 0;
        let mut byte = text.len();
        for (i, c) in text.char_indices() {
            if units >= col {
                byte = i;
                break;
            }
            units += c.len_utf16();
        }
        self.to_normalized(start + byte)
    }

    /// Number of lines.
    pub fn line_count(&self) -> usize {
        self.line_starts.len()
    }
}

impl SourceView for SourceFile {
    fn name(&self) -> &str {
        &self.name
    }

    fn resolve(&self, span: Span) -> (Location, Location) {
        let start = self.location(span.start);
        let end = if span.end <= span.start {
            Location {
                line: start.line,
                column: start.column + 1,
            }
        } else {
            self.location_original(self.to_original_end(span.end), true)
        };
        (start, end)
    }

    fn line_text(&self, line: usize) -> Option<&str> {
        if line == 0 || line > self.line_starts.len() {
            return None;
        }
        Some(self.line_slice(line - 1))
    }
}

fn floor_char_boundary(s: &str, mut i: usize) -> usize {
    if i >= s.len() {
        return s.len();
    }
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// NFC-normalizes `original`, recording which regions changed. Normalization
/// is done per grapheme cluster, which keeps the map precise; if that ever
/// disagrees with whole-text NFC, it falls back to whole lines, which is
/// always exact (nothing composes or reorders across `\n`).
fn normalize(original: &str) -> (String, Vec<Change>) {
    if is_nfc_quick(original.chars()) == IsNormalized::Yes {
        return (original.to_owned(), Vec::new());
    }
    let whole: String = original.nfc().collect();
    let by_cluster = normalize_by(original.grapheme_indices(true));
    if by_cluster.0 == whole {
        return by_cluster;
    }
    let lines = original.split_inclusive('\n').scan(0usize, |pos, line| {
        let start = *pos;
        *pos += line.len();
        Some((start, line))
    });
    let by_line = normalize_by(lines);
    if by_line.0 == whole {
        by_line
    } else {
        // Cannot happen; stay correct about the text even if the map is coarse.
        let change = Change {
            norm_start: 0,
            norm_end: whole.len(),
            orig_start: 0,
            orig_end: original.len(),
        };
        (whole, vec![change])
    }
}

fn normalize_by<'a>(pieces: impl Iterator<Item = (usize, &'a str)>) -> (String, Vec<Change>) {
    let mut out = String::new();
    let mut changes: Vec<Change> = Vec::new();
    for (orig_start, piece) in pieces {
        let norm_start = out.len();
        if is_nfc_quick(piece.chars()) == IsNormalized::Yes {
            out.push_str(piece);
            continue;
        }
        out.extend(piece.nfc());
        if out.get(norm_start..) == Some(piece) {
            continue;
        }
        let change = Change {
            norm_start,
            norm_end: out.len(),
            orig_start,
            orig_end: orig_start + piece.len(),
        };
        // Merge with an adjacent change to keep the list short.
        match changes.last_mut() {
            Some(last) if last.norm_end == norm_start && last.orig_end == orig_start => {
                last.norm_end = change.norm_end;
                last.orig_end = change.orig_end;
            }
            _ => changes.push(change),
        }
    }
    (out, changes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bom_is_removed() {
        let f = SourceFile::new("a", "\u{FEFF}x");
        assert_eq!(f.text(), "x");
        assert_eq!(f.location(0), Location { line: 1, column: 1 });
    }

    #[test]
    fn nfc_and_mapping() {
        // U+0A36 (precomposed ਸ਼) decomposes in NFC to U+0A38 U+0A3C.
        let f = SourceFile::new("a", "\u{0A36}ਹਿਰ x");
        assert_eq!(f.text(), "\u{0A38}\u{0A3C}ਹਿਰ x");
        let x = f.text().find('x').unwrap();
        assert_eq!(f.location(x), Location { line: 1, column: 5 });
        assert_eq!(f.to_original(x), f.original().find('x').unwrap());
    }

    #[test]
    fn columns_count_graphemes() {
        let f = SourceFile::new("a", "ਜੇ ਗਿਣਤੀ > ੫\nab");
        let gt = f.text().find('>').unwrap();
        assert_eq!(f.location(gt), Location { line: 1, column: 7 });
        let b = f.text().find('b').unwrap();
        assert_eq!(f.location(b), Location { line: 2, column: 2 });
    }

    #[test]
    fn crlf_lines() {
        let f = SourceFile::new("a", "x\r\ny");
        assert_eq!(f.line_text(1), Some("x"));
        assert_eq!(f.line_text(2), Some("y"));
        assert_eq!(f.location(3), Location { line: 2, column: 1 });
    }

    #[test]
    fn invalid_utf8() {
        let err = SourceFile::from_bytes("a", b"ab\n\xffc").unwrap_err();
        assert_eq!(err.diagnostic.code, Code::E0007);
        let (loc, _) = err.file.resolve(err.diagnostic.span.unwrap());
        assert_eq!(loc, Location { line: 2, column: 1 });
    }
}

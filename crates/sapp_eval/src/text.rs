//! ਲਿਖਤ (text) values: always NFC, measured in grapheme clusters (SPEC §5.3).

use std::cell::OnceCell;
use std::rc::Rc;
use unicode_normalization::{is_nfc_quick, IsNormalized, UnicodeNormalization};
use unicode_segmentation::UnicodeSegmentation;

/// An immutable, NFC-normalized text with cached grapheme boundaries.
#[derive(Clone)]
pub struct Text(Rc<Inner>);

struct Inner {
    s: String,
    /// Byte offset of each grapheme start, plus the total length at the end.
    bounds: OnceCell<Vec<usize>>,
}

impl Text {
    /// Creates text, normalizing to NFC.
    pub fn new(s: impl Into<String>) -> Text {
        let s: String = s.into();
        let s = if is_nfc_quick(s.chars()) == IsNormalized::Yes {
            s
        } else {
            s.nfc().collect()
        };
        Text(Rc::new(Inner {
            s,
            bounds: OnceCell::new(),
        }))
    }

    /// The text.
    pub fn as_str(&self) -> &str {
        &self.0.s
    }

    fn bounds(&self) -> &[usize] {
        self.0.bounds.get_or_init(|| {
            let mut b: Vec<usize> = self.0.s.grapheme_indices(true).map(|(i, _)| i).collect();
            b.push(self.0.s.len());
            b
        })
    }

    /// Length in grapheme clusters.
    pub fn len(&self) -> usize {
        if self.0.s.is_ascii() {
            // ASCII without CR LF pairs: one grapheme per byte.
            if !self.0.s.contains("\r\n") {
                return self.0.s.len();
            }
        }
        self.bounds().len().saturating_sub(1)
    }

    /// Whether the text is empty.
    pub fn is_empty(&self) -> bool {
        self.0.s.is_empty()
    }

    /// The `i`-th grapheme cluster.
    pub fn grapheme(&self, i: usize) -> Option<&str> {
        let b = self.bounds();
        let (start, end) = (*b.get(i)?, *b.get(i + 1)?);
        self.0.s.get(start..end)
    }

    /// Graphemes `from..to` (clamped).
    pub fn slice(&self, from: usize, to: usize) -> &str {
        let b = self.bounds();
        let n = b.len().saturating_sub(1);
        let (from, to) = (from.min(n), to.min(n));
        if from >= to {
            return "";
        }
        match (b.get(from), b.get(to)) {
            (Some(&s), Some(&e)) => self.0.s.get(s..e).unwrap_or_default(),
            _ => "",
        }
    }

    /// Iterates grapheme clusters.
    pub fn graphemes(&self) -> impl Iterator<Item = &str> {
        self.0.s.graphemes(true)
    }

    /// Whether `needle` occurs starting and ending on grapheme boundaries.
    pub fn contains(&self, needle: &Text) -> bool {
        self.find(needle, 0).is_some()
    }

    /// Grapheme index of the first occurrence at or after grapheme `from`.
    pub fn find(&self, needle: &Text, from: usize) -> Option<usize> {
        let b = self.bounds();
        if needle.is_empty() {
            return (from <= b.len().saturating_sub(1)).then_some(from);
        }
        let n = needle.as_str();
        for (gi, &start) in b.iter().enumerate().skip(from) {
            let Some(rest) = self.0.s.get(start..) else {
                continue;
            };
            if rest.starts_with(n) && b.binary_search(&(start + n.len())).is_ok() {
                return Some(gi);
            }
        }
        None
    }

    /// Number of non-overlapping occurrences.
    pub fn count(&self, needle: &Text) -> usize {
        if needle.is_empty() {
            return self.len() + 1;
        }
        let mut count = 0;
        let mut from = 0;
        while let Some(i) = self.find(needle, from) {
            count += 1;
            from = i + needle.len().max(1);
        }
        count
    }

    /// Pointer identity.
    pub fn ptr_eq(&self, other: &Text) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl PartialEq for Text {
    fn eq(&self, o: &Text) -> bool {
        self.as_str() == o.as_str()
    }
}

impl std::fmt::Debug for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphemes() {
        let t = Text::new("ਪੰਜਾਬ");
        assert_eq!(t.len(), 3);
        assert_eq!(t.grapheme(0), Some("ਪੰ"));
        assert_eq!(t.grapheme(1), Some("ਜਾ"));
        assert_eq!(t.slice(1, 3), "ਜਾਬ");
        assert_eq!(Text::new("ਸੱਪ").len(), 2);
        assert_eq!(Text::new("abc").len(), 3);
        assert_eq!(Text::new("a\r\nb").len(), 3);
    }

    #[test]
    fn nfc_on_creation() {
        assert_eq!(Text::new("\u{0A36}"), Text::new("\u{0A38}\u{0A3C}"));
    }

    #[test]
    fn contains_respects_graphemes() {
        let t = Text::new("ਕਿਤਾਬ");
        assert!(!t.contains(&Text::new("ਕ")));
        assert!(t.contains(&Text::new("ਕਿ")));
        assert!(t.contains(&Text::new("")));
        assert_eq!(Text::new("ਆਆਆ").count(&Text::new("ਆ")), 3);
    }
}

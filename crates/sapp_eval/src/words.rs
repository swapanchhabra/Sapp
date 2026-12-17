//! Punjabi words used when showing values (not messages, so not in the
//! diagnostic catalogue). 🔎 REVIEW (DECISIONS D019).

/// "module"
pub const MODULE: &str = "ਮੋਡੀਊਲ";
/// "file"
pub const FILE: &str = "ਫ਼ਾਈਲ";
/// "object" (shown for instances without `__ਲਿਖਤ__`)
pub const OBJECT: &str = "ਵਸਤੂ";
/// File error reason: not found.
pub const FILE_NOT_FOUND: &str = "ਨਹੀਂ ਮਿਲੀ";
/// File error reason: permission denied.
pub const FILE_NO_PERMISSION: &str = "ਇਜਾਜ਼ਤ ਨਹੀਂ";
/// File error reason: anything else.
pub const FILE_OTHER: &str = "ਗਲਤੀ";

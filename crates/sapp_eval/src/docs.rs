//! Generates `docs/builtins.md` from the tables in `keywords.toml`.

use sapp_syntax::keywords::*;

fn review(r: bool) -> &'static str {
    if r {
        " 🔎"
    } else {
        ""
    }
}

/// The text of `docs/builtins.md`.
pub fn builtins_markdown() -> String {
    let mut s = String::from(
        "# Sapp built-ins\n\n\
         <!-- Generated from keywords.toml. Do not edit by hand.\n     \
         Regenerate with: SAPP_BLESS=1 cargo test -p sapp_eval -->\n\n\
         🔎 marks names that still need the maintainer's review. All names are\n\
         matched with nukta folding (DECISIONS D007).\n\n## Functions\n\n| Sapp | id |\n|---|---|\n",
    );
    for b in Builtin::ALL {
        s.push_str(&format!(
            "| `{}`{} | {} |\n",
            b.canonical(),
            review(b.under_review()),
            b.id()
        ));
    }
    s.push_str("\n### Keyword arguments\n\n| Function | Argument |\n|---|---|\n");
    for &p in Parameter::ALL {
        s.push_str(&format!(
            "| `{}` | `{}`{} |\n",
            p.builtin().canonical(),
            p.canonical(),
            review(p.under_review())
        ));
    }
    s.push_str("\n## Types\n\n| Sapp | id |\n|---|---|\n");
    for t in BuiltinType::ALL {
        s.push_str(&format!(
            "| `{}`{} | {} |\n",
            t.canonical(),
            review(t.under_review()),
            t.id()
        ));
    }
    s.push_str("\n## Methods of built-in types\n\n| Type | Method | id |\n|---|---|---|\n");
    for m in Method::ALL {
        let owner = match m.owner() {
            MethodOwner::Type(t) => t.canonical(),
            MethodOwner::File => crate::words::FILE,
        };
        s.push_str(&format!(
            "| `{owner}` | `{}`{} | {} |\n",
            m.canonical(),
            review(m.under_review()),
            m.id()
        ));
    }
    s.push_str("\n## Exceptions\n\n| Sapp | Parent | id |\n|---|---|---|\n");
    for e in BuiltinException::ALL {
        let parent = e
            .parent()
            .map(|p| format!("`{}`", p.canonical()))
            .unwrap_or_default();
        s.push_str(&format!(
            "| `{}`{} | {parent} | {} |\n",
            e.canonical(),
            review(e.under_review()),
            e.id()
        ));
    }
    s.push_str("\n## Special methods\n\n| Sapp | id |\n|---|---|\n");
    for m in SpecialMethod::ALL {
        s.push_str(&format!(
            "| `{}`{} | {} |\n",
            m.canonical(),
            review(m.under_review()),
            m.id()
        ));
    }
    s.push_str("\n## Standard library\n\n| Module | Member |\n|---|---|\n");
    for m in ModuleMember::ALL {
        s.push_str(&format!(
            "| `{}` | `{}`{} |\n",
            m.module().canonical(),
            m.canonical(),
            review(m.under_review())
        ));
    }
    s
}

#[cfg(test)]
mod tests {
    #[test]
    fn builtins_md_is_up_to_date() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/builtins.md");
        let expected = super::builtins_markdown();
        if std::env::var_os("SAPP_BLESS").is_some() {
            std::fs::write(path, &expected).unwrap();
        }
        let actual = std::fs::read_to_string(path).unwrap_or_default();
        assert!(
            actual == expected,
            "docs/builtins.md is out of date; run `SAPP_BLESS=1 cargo test -p sapp_eval`"
        );
    }
}

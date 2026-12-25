//! UAPI header index: parse `linux/*.h`-style headers into a symbol
//! database and regenerate canonical header text.
//!
//! Mechanism layer only — understands the subset of C the kernel UAPI
//! uses: `#define NAME value`, `enum name { A = 1, ... };`, and
//! `struct name { type field; ... };` with comments and preprocessor
//! conditionals tracked but not evaluated.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A parsed `#define` constant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Define {
    /// Macro name.
    pub name: String,
    /// Replacement text (trimmed).
    pub value: String,
}

/// A parsed enum member.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnumMember {
    /// Member name.
    pub name: String,
    /// Explicit value text when present (`None` = implicit +1).
    pub value: Option<String>,
}

/// A parsed enum.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnumDef {
    /// Enum tag name (`None` for anonymous).
    pub name: Option<String>,
    /// Members in declaration order.
    pub members: Vec<EnumMember>,
}

/// A parsed struct field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StructField {
    /// Declaration text (type + declarators), comments stripped.
    pub decl: String,
}

/// A parsed struct.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StructDef {
    /// Struct tag name.
    pub name: String,
    /// Fields in declaration order.
    pub fields: Vec<StructField>,
}

/// Symbols extracted from one header file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeaderSymbols {
    /// `#define` constants.
    pub defines: Vec<Define>,
    /// Enums.
    pub enums: Vec<EnumDef>,
    /// Structs.
    pub structs: Vec<StructDef>,
}

/// Errors from the header parser.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum HeaderError {
    /// Unterminated `enum {` / `struct {` block.
    #[error("unterminated block at line {0}")]
    Unterminated(usize),
    /// Malformed enum member.
    #[error("bad enum member at line {0}: {1}")]
    BadEnumMember(usize, String),
}

fn strip_comment(line: &str) -> &str {
    // Naive but adequate for UAPI: cut at first // outside strings.
    // UAPI headers rarely embed // in strings; /* */ handled by caller.
    match line.find("//") {
        Some(i) => &line[..i],
        None => line,
    }
}

/// Remove `/* ... */` comments (single- and multi-line aware via
/// caller feeding joined logical lines where needed).
pub fn strip_block_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut rest = src;
    while let Some(i) = rest.find("/*") {
        out.push_str(&rest[..i]);
        match rest[i..].find("*/") {
            Some(j) => rest = &rest[i + j + 2..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

/// Parse one header's worth of C source into symbols.
pub fn parse_header(src: &str) -> Result<HeaderSymbols, HeaderError> {
    let cleaned = strip_block_comments(src);
    let mut syms = HeaderSymbols::default();
    let mut lines = cleaned.lines().enumerate().peekable();

    while let Some((idx, raw)) = lines.next() {
        let lineno = idx + 1;
        let line = strip_comment(raw).trim();
        if line.is_empty() || line.starts_with('#') {
            // #define handled below only for object-like macros
            if let Some(def) = line.strip_prefix("#define") {
                parse_define(def.trim(), &mut syms);
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("enum") {
            parse_enum(rest.trim(), lineno, &mut lines, &mut syms)?;
            continue;
        }
        if let Some(rest) = line.strip_prefix("struct") {
            parse_struct(rest.trim(), lineno, &mut lines, &mut syms)?;
            continue;
        }
    }
    Ok(syms)
}

fn parse_define(text: &str, syms: &mut HeaderSymbols) {
    // object-like only: NAME value (skip function-like NAME(...))
    let mut it = text.splitn(2, char::is_whitespace);
    let name = match it.next() {
        Some(n) if !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => n,
        _ => return,
    };
    let rest = it.next().unwrap_or("").trim();
    if rest.starts_with('(') {
        return; // function-like macro
    }
    syms.defines.push(Define {
        name: name.to_string(),
        value: rest.to_string(),
    });
}

/// Consume lines until `};` collecting enum members.
fn parse_enum<'a>(
    head: &str,
    lineno: usize,
    lines: &mut std::iter::Peekable<std::iter::Enumerate<std::str::Lines<'a>>>,
    syms: &mut HeaderSymbols,
) -> Result<(), HeaderError> {
    // head may be "name {" or "name {" incomplete; members may start on same line
    let (name, inline) = split_tag(head);
    let mut members = Vec::new();
    let mut buf = inline.to_string();
    loop {
        // process complete "member," / "member = val," chunks in buf
        while let Some((mem, rest)) = take_member(&buf) {
            members.push(mem);
            buf = rest.to_string();
        }
        if buf.contains("};") {
            // trailing fragment before };
            let pre = buf.split("};").next().unwrap_or("");
            if !pre.trim().trim_end_matches(',').trim().is_empty() {
                members.push(parse_member(pre.trim().trim_end_matches(','), lineno)?);
            }
            break;
        }
        match lines.next() {
            Some((i, l)) => {
                buf.push(' ');
                buf.push_str(strip_comment(l).trim());
                let _ = i;
            }
            None => return Err(HeaderError::Unterminated(lineno)),
        }
    }
    syms.enums.push(EnumDef {
        name: if name.is_empty() {
            None
        } else {
            Some(name.to_string())
        },
        members,
    });
    Ok(())
}

fn parse_struct<'a>(
    head: &str,
    lineno: usize,
    lines: &mut std::iter::Peekable<std::iter::Enumerate<std::str::Lines<'a>>>,
    syms: &mut HeaderSymbols,
) -> Result<(), HeaderError> {
    let (name, inline) = split_tag(head);
    let mut fields = Vec::new();
    let mut buf = inline.to_string();
    loop {
        if buf.contains("};") {
            let pre = buf.split("};").next().unwrap_or("");
            for decl in pre.split(';') {
                let d = decl.trim();
                if !d.is_empty() {
                    fields.push(StructField {
                        decl: d.to_string(),
                    });
                }
            }
            break;
        }
        match lines.next() {
            Some((_, l)) => {
                buf.push('\n');
                buf.push_str(strip_comment(l).trim());
            }
            None => return Err(HeaderError::Unterminated(lineno)),
        }
    }
    syms.structs.push(StructDef {
        name: name.to_string(),
        fields,
    });
    Ok(())
}

/// Split `name { ...rest` or `{ ...rest` into (tag, inline-body).
fn split_tag(head: &str) -> (&str, &str) {
    match head.find('{') {
        Some(i) => (head[..i].trim(), &head[i + 1..]),
        None => (head.trim(), ""),
    }
}

/// Take one `member,` or `member = val,` chunk ending at a top-level
/// comma or `}`; returns (member-text, remaining).
fn take_member(buf: &str) -> Option<(EnumMember, &str)> {
    // members have no nested braces in UAPI enums; find ',' or '}'
    let end = buf.find([',', '}'])?;
    let mem = buf[..end].trim();
    if mem.is_empty() {
        return None;
    }
    let rest = &buf[end..];
    let rest = rest.strip_prefix(',').unwrap_or(rest);
    Some((
        parse_member(mem, 0).unwrap_or(EnumMember {
            name: mem.to_string(),
            value: None,
        }),
        rest,
    ))
}

fn parse_member(text: &str, _line: usize) -> Result<EnumMember, HeaderError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(HeaderError::BadEnumMember(_line, text.to_string()));
    }
    match text.split_once('=') {
        Some((n, v)) => Ok(EnumMember {
            name: n.trim().to_string(),
            value: Some(v.trim().to_string()),
        }),
        None => Ok(EnumMember {
            name: text.to_string(),
            value: None,
        }),
    }
}

/// Symbol database across many headers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolIndex {
    /// header path → symbols.
    pub headers: BTreeMap<String, HeaderSymbols>,
}

impl SymbolIndex {
    /// Add parsed symbols for a header path.
    pub fn add(&mut self, path: &str, syms: HeaderSymbols) {
        self.headers.insert(path.to_string(), syms);
    }

    /// All define names containing `query` (case-insensitive).
    pub fn find_defines(&self, query: &str) -> Vec<(&str, &Define)> {
        let q = query.to_lowercase();
        let mut out = Vec::new();
        for (h, syms) in &self.headers {
            for d in &syms.defines {
                if d.name.to_lowercase().contains(&q) {
                    out.push((h.as_str(), d));
                }
            }
        }
        out
    }

    /// Look up a define by exact name.
    pub fn define(&self, name: &str) -> Option<(&str, &Define)> {
        for (h, syms) in &self.headers {
            if let Some(d) = syms.defines.iter().find(|d| d.name == name) {
                return Some((h.as_str(), d));
            }
        }
        None
    }

    /// Number of headers indexed.
    pub fn len(&self) -> usize {
        self.headers.len()
    }

    /// Whether the index is empty.
    pub fn is_empty(&self) -> bool {
        self.headers.is_empty()
    }
}

/// Render symbols back to canonical C header text.
pub fn render_symbols(syms: &HeaderSymbols) -> String {
    let mut out = String::new();
    for d in &syms.defines {
        let _ =
            std::fmt::Write::write_fmt(&mut out, format_args!("#define {} {}\n", d.name, d.value));
    }
    for e in &syms.enums {
        let tag = e.name.as_deref().unwrap_or("");
        let _ = std::fmt::Write::write_fmt(&mut out, format_args!("enum {tag} {{\n"));
        for m in &e.members {
            match &m.value {
                Some(v) => {
                    let _ = std::fmt::Write::write_fmt(
                        &mut out,
                        format_args!("    {} = {v},\n", m.name),
                    );
                }
                None => {
                    let _ = std::fmt::Write::write_fmt(&mut out, format_args!("    {},\n", m.name));
                }
            }
        }
        out.push_str("};\n\n");
    }
    for s in &syms.structs {
        let _ = std::fmt::Write::write_fmt(&mut out, format_args!("struct {} {{\n", s.name));
        for f in &s.fields {
            let _ = std::fmt::Write::write_fmt(&mut out, format_args!("    {};\n", f.decl));
        }
        out.push_str("};\n\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = r#"
/* SPDX-License-Identifier: GPL-2.0 */
#ifndef _LINUX_FIXTURE_H
#define _LINUX_FIXTURE_H

#define FIXTURE_MAGIC 0x46495854
#define FIXTURE_VERSION 3
#define ARRAY_LEN(a) (sizeof(a)/sizeof((a)[0]))

enum fixture_state {
    FIXTURE_IDLE,
    FIXTURE_RUNNING = 10,
    FIXTURE_DONE,
};

struct fixture_req {
    __u32 type;
    __u64 flags; /* trailing comment */
    char name[32];
};

#endif
"#;

    #[test]
    fn parse_defines_skips_function_like() {
        let s = parse_header(FIXTURE).unwrap();
        let names: Vec<_> = s.defines.iter().map(|d| d.name.as_str()).collect();
        assert!(names.contains(&"FIXTURE_MAGIC"));
        assert!(names.contains(&"FIXTURE_VERSION"));
        assert!(!names.contains(&"ARRAY_LEN"));
        assert_eq!(
            s.defines
                .iter()
                .find(|d| d.name == "FIXTURE_MAGIC")
                .unwrap()
                .value,
            "0x46495854"
        );
    }

    #[test]
    fn parse_enum_members_with_values() {
        let s = parse_header(FIXTURE).unwrap();
        let e = &s.enums[0];
        assert_eq!(e.name.as_deref(), Some("fixture_state"));
        assert_eq!(e.members.len(), 3);
        assert_eq!(e.members[0].name, "FIXTURE_IDLE");
        assert_eq!(e.members[1].value.as_deref(), Some("10"));
        assert_eq!(e.members[2].name, "FIXTURE_DONE");
    }

    #[test]
    fn parse_struct_fields() {
        let s = parse_header(FIXTURE).unwrap();
        let st = &s.structs[0];
        assert_eq!(st.name, "fixture_req");
        assert_eq!(st.fields.len(), 3);
        assert!(st.fields[0].decl.contains("__u32 type"));
        assert!(!st.fields[1].decl.contains("comment"));
    }

    #[test]
    fn index_find_and_define() {
        let mut idx = SymbolIndex::default();
        idx.add("linux/fixture.h", parse_header(FIXTURE).unwrap());
        let hits = idx.find_defines("fixture");
        assert!(hits.iter().any(|(h, _)| *h == "linux/fixture.h"));
        let (h, d) = idx.define("FIXTURE_VERSION").unwrap();
        assert_eq!(h, "linux/fixture.h");
        assert_eq!(d.value, "3");
        assert!(idx.define("NOPE").is_none());
    }

    #[test]
    fn unterminated_block_errors() {
        let bad = "enum x {\n  A,\n";
        assert!(matches!(
            parse_header(bad),
            Err(HeaderError::Unterminated(_))
        ));
    }

    #[test]
    fn strip_block_comments_multiline() {
        let s = strip_block_comments("a /* x\ny */ b");
        assert_eq!(s, "a  b");
    }
}

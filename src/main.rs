#![forbid(unsafe_code)]

//! kernel-headers — UAPI header index CLI.
//!
//! Commands:
//!   parse <file.h>              print parsed symbols as JSON
//!   render <file.h>             parse then regenerate canonical header
//!   index <dir> <out.json>      scan dir/*.h into a SymbolIndex JSON
//!   find <index.json> <query>   substring-search define names
//!   show <index.json> <name>    exact define lookup
//!   demo                        parse a built-in fixture end-to-end

use sigmaos_kernel_headers_lib::uapi::{self, SymbolIndex};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn read(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("read {path}: {e}"))
}

fn index_dir(dir: &Path) -> Result<SymbolIndex, String> {
    let mut idx = SymbolIndex::default();
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("read_dir {}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().map(|x| x == "h").unwrap_or(false))
        .collect();
    entries.sort();
    for p in entries {
        let src = read(&p.to_string_lossy())?;
        let rel = p
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let syms = uapi::parse_header(&src).map_err(|e| format!("{}: {e}", p.display()))?;
        idx.add(&rel, syms);
    }
    Ok(idx)
}

const DEMO_HEADER: &str = r#"
#define DEMO_MAGIC 0x4b524e4c
#define DEMO_VERSION 1

enum demo_op {
    DEMO_OP_READ,
    DEMO_OP_WRITE = 5,
    DEMO_OP_IOCTL,
};

struct demo_msg {
    __u32 op;
    __u64 payload;
};
"#;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        eprintln!("usage: kernel-headers parse|render <file.h> | index <dir> <out.json> | find|show <index.json> <query|name> | demo");
        return ExitCode::from(2);
    };
    let res: Result<String, String> = (|| match cmd {
        "parse" => {
            let p = args.get(1).ok_or("usage: parse <file.h>")?;
            let syms = uapi::parse_header(&read(p)?).map_err(|e| e.to_string())?;
            Ok(serde_json::to_string_pretty(&syms).map_err(|e| e.to_string())?)
        }
        "render" => {
            let p = args.get(1).ok_or("usage: render <file.h>")?;
            let syms = uapi::parse_header(&read(p)?).map_err(|e| e.to_string())?;
            Ok(uapi::render_symbols(&syms))
        }
        "index" => {
            let dir = args.get(1).ok_or("usage: index <dir> <out.json>")?;
            let out = args.get(2).ok_or("usage: index <dir> <out.json>")?;
            let idx = index_dir(Path::new(dir))?;
            let json = serde_json::to_string_pretty(&idx).map_err(|e| e.to_string())?;
            std::fs::write(out, &json).map_err(|e| format!("write {out}: {e}"))?;
            Ok(format!("indexed {} headers -> {out}", idx.len()))
        }
        "find" => {
            let idxp = args.get(1).ok_or("usage: find <index.json> <query>")?;
            let q = args.get(2).ok_or("missing query")?;
            let idx: SymbolIndex = serde_json::from_str(&read(idxp)?).map_err(|e| e.to_string())?;
            let hits = idx.find_defines(q);
            if hits.is_empty() {
                return Ok("(no matches)".to_string());
            }
            Ok(hits
                .iter()
                .map(|(h, d)| format!("{h}: {} = {}", d.name, d.value))
                .collect::<Vec<_>>()
                .join("\n"))
        }
        "show" => {
            let idxp = args.get(1).ok_or("usage: show <index.json> <name>")?;
            let name = args.get(2).ok_or("missing name")?;
            let idx: SymbolIndex = serde_json::from_str(&read(idxp)?).map_err(|e| e.to_string())?;
            match idx.define(name) {
                Some((h, d)) => Ok(format!("{h}: {} = {}", d.name, d.value)),
                None => Err(format!("not found: {name}")),
            }
        }
        "demo" => {
            let syms = uapi::parse_header(DEMO_HEADER).map_err(|e| e.to_string())?;
            Ok(format!(
                "defines={} enums={} structs={}\n{}",
                syms.defines.len(),
                syms.enums.len(),
                syms.structs.len(),
                uapi::render_symbols(&syms)
            ))
        }
        other => Err(format!("unknown command: {other}")),
    })();
    match res {
        Ok(out) => {
            println!("{out}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

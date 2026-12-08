#![forbid(unsafe_code)]
//! SigmaOS-sticky-notes — sticky notes manager CLI.
//!
//! Commands (state persisted to --file PATH or $XDG_DATA_HOME/sigmaos/sticky-notes.txt):
//!   add "text" [--color yellow|pink|blue|green|orange|purple]
//!   list | get <id> | remove <id> | text <id> "new text"
//!   move <id> <x> <y> | raise <id> | size <id> <w> <h>
//!   opacity <id> <0-100> | lock <id> on|off | clear

use sigmaos_sticky_notes::{NoteColor, StickyNotesManager};
use std::path::PathBuf;
use std::process::ExitCode;

fn state_path() -> PathBuf {
    std::env::var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/share")
        })
        .join("sigmaos/sticky-notes.txt")
}

fn load(path: &PathBuf) -> StickyNotesManager {
    std::fs::read_to_string(path)
        .map(|s| StickyNotesManager::deserialize(&s))
        .unwrap_or_default()
}

fn save(m: &StickyNotesManager, path: &PathBuf) -> Result<(), String> {
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, m.serialize()).map_err(|e| e.to_string())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut path = state_path();
    let mut rest = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--file" && i + 1 < args.len() {
            path = PathBuf::from(&args[i + 1]);
            i += 2;
        } else {
            rest.push(args[i].clone());
            i += 1;
        }
    }
    if rest.is_empty() {
        eprintln!("usage: sticky-notes [--file PATH] add|list|get|remove|text|move|raise|size|opacity|lock|clear ...");
        return ExitCode::from(2);
    }
    let cmd = rest[0].as_str();
    let mut m = load(&path);
    let fail = |e: String| {
        eprintln!("error: {e}");
        ExitCode::FAILURE
    };
    let num = |s: Option<&String>| s.and_then(|v| v.parse::<u64>().ok());
    let code = match cmd {
        "add" => {
            let Some(text) = rest.get(1) else {
                return ExitCode::from(2);
            };
            let mut color = NoteColor::Yellow;
            let mut j = 2;
            while j < rest.len() {
                if rest[j] == "--color" {
                    if let Some(c) = rest.get(j + 1).and_then(|s| NoteColor::parse(s)) {
                        color = c;
                    }
                    j += 2;
                } else {
                    j += 1;
                }
            }
            let id = m.add_note(text, color);
            match save(&m, &path) {
                Ok(()) => {
                    println!("added note {id}");
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e),
            }
        }
        "list" => {
            for n in m.paint_order() {
                println!(
                    "{} [{}] ({},{}) {}x{} op{}{} {}",
                    n.id,
                    n.color.as_str(),
                    n.x,
                    n.y,
                    n.width,
                    n.height,
                    n.opacity,
                    if n.locked { " locked" } else { "" },
                    n.text.replace('\n', " ")
                );
            }
            ExitCode::SUCCESS
        }
        "get" => match num(rest.get(1)).and_then(|id| m.get(id)) {
            Some(n) => {
                println!(
                    "id={} color={} pos=({},{}) size={}x{} z={} op={} locked={}\n{}",
                    n.id,
                    n.color.as_str(),
                    n.x,
                    n.y,
                    n.width,
                    n.height,
                    n.z_order,
                    n.opacity,
                    n.locked,
                    n.text
                );
                ExitCode::SUCCESS
            }
            None => fail("note not found".into()),
        },
        "remove" => {
            let Some(id) = num(rest.get(1)) else {
                return ExitCode::from(2);
            };
            if m.remove(id) {
                match save(&m, &path) {
                    Ok(()) => {
                        println!("removed {id}");
                        ExitCode::SUCCESS
                    }
                    Err(e) => fail(e),
                }
            } else {
                fail(format!("note {id} not found"))
            }
        }
        "text" => {
            let (Some(id), Some(text)) = (num(rest.get(1)), rest.get(2)) else {
                return ExitCode::from(2);
            };
            if m.update_text(id, text) {
                match save(&m, &path) {
                    Ok(()) => {
                        println!("updated {id}");
                        ExitCode::SUCCESS
                    }
                    Err(e) => fail(e),
                }
            } else {
                fail(format!("note {id} not found"))
            }
        }
        "move" => {
            let (Some(id), Some(x), Some(y)) = (
                num(rest.get(1)),
                rest.get(2).and_then(|s| s.parse().ok()),
                rest.get(3).and_then(|s| s.parse().ok()),
            ) else {
                return ExitCode::from(2);
            };
            if m.move_note(id, x, y) {
                match save(&m, &path) {
                    Ok(()) => {
                        println!("moved {id} to ({x},{y})");
                        ExitCode::SUCCESS
                    }
                    Err(e) => fail(e),
                }
            } else {
                fail(format!("note {id} not found"))
            }
        }
        "raise" => {
            let Some(id) = num(rest.get(1)) else {
                return ExitCode::from(2);
            };
            m.raise(id);
            match save(&m, &path) {
                Ok(()) => {
                    println!("raised {id}");
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e),
            }
        }
        "size" | "opacity" | "lock" => {
            let Some(id) = num(rest.get(1)) else {
                return ExitCode::from(2);
            };
            let Some(n) = m.get_mut(id) else {
                return fail(format!("note {id} not found"));
            };
            match cmd {
                "size" => {
                    let (Some(w), Some(h)) = (
                        rest.get(2).and_then(|s| s.parse().ok()),
                        rest.get(3).and_then(|s| s.parse().ok()),
                    ) else {
                        return ExitCode::from(2);
                    };
                    n.width = w;
                    n.height = h;
                }
                "opacity" => {
                    let Some(o) = rest
                        .get(2)
                        .and_then(|s| s.parse::<u8>().ok())
                        .filter(|v| *v <= 100)
                    else {
                        return fail("opacity must be 0-100".into());
                    };
                    n.opacity = o;
                }
                _ => {
                    let Some(v) = rest.get(2).map(|s| s == "on" || s == "true" || s == "1") else {
                        return ExitCode::from(2);
                    };
                    n.locked = v;
                }
            }
            match save(&m, &path) {
                Ok(()) => {
                    println!("updated {id}");
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e),
            }
        }
        "clear" => {
            let ids: Vec<u64> = m.paint_order().iter().map(|n| n.id).collect();
            for id in ids {
                m.remove(id);
            }
            match save(&m, &path) {
                Ok(()) => {
                    println!("cleared");
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e),
            }
        }
        _ => {
            eprintln!("unknown command: {cmd}");
            ExitCode::from(2)
        }
    };
    code
}

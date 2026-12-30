use std::{env, fs, io, path::{Path, PathBuf}, process::ExitCode};

const HELP: &str = "diskhog [PATH] [-n COUNT]\n\n\
Shows the largest entries in PATH (default: current directory).\n  -n COUNT    number of entries to show (default: 10)\n  -h, --help  show this help";

struct Entry {
    name: String,
    size: u64,
}

/// Sums file sizes recursively. Symlinks are not followed,
/// unreadable entries are counted and skipped.
fn size_of(path: &Path, skipped: &mut u64) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        *skipped += 1;
        return 0;
    };
    if !meta.is_dir() {
        return meta.len();
    }
    let Ok(children) = fs::read_dir(path) else {
        *skipped += 1;
        return 0;
    };
    let mut total = 0;
    for child in children {
        match child {
            Ok(c) => total += size_of(&c.path(), skipped),
            Err(_) => *skipped += 1,
        }
    }
    total
}

/// All direct entries of a directory, largest first.
fn scan(root: &Path, skipped: &mut u64) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for child in fs::read_dir(root)? {
        let child = child?;
        let mut name = child.file_name().to_string_lossy().into_owned();
        if child.file_type()?.is_dir() {
            name.push('/');
        }
        entries.push(Entry { name, size: size_of(&child.path(), skipped) });
    }
    entries.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name)));
    Ok(entries)
}

fn human(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn bar(size: u64, max: u64) -> String {
    const WIDTH: usize = 20;
    let filled = if max == 0 {
        0
    } else {
        (size as f64 / max as f64 * WIDTH as f64).round() as usize
    };
    format!("{}{}", "█".repeat(filled), "░".repeat(WIDTH - filled))
}

fn parse(args: impl Iterator<Item = String>) -> Result<Option<(PathBuf, usize)>, String> {
    let mut path = PathBuf::from(".");
    let mut limit = 10;
    let mut args = args;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "-n" => {
                limit = args
                    .next()
                    .and_then(|v| v.parse().ok())
                    .ok_or("-n requires a number")?;
            }
            a if a.starts_with('-') => return Err(format!("Unknown option: {a}")),
            _ => path = PathBuf::from(arg),
        }
    }
    Ok(Some((path, limit)))
}

fn main() -> ExitCode {
    let (path, limit) = match parse(env::args().skip(1)) {
        Ok(Some(v)) => v,
        Ok(None) => {
            println!("{HELP}");
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("{e}\n\n{HELP}");
            return ExitCode::from(2);
        }
    };

    let mut skipped = 0;
    let entries = match scan(&path, &mut skipped) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("Cannot read {}: {e}", path.display());
            return ExitCode::FAILURE;
        }
    };

    let total: u64 = entries.iter().map(|e| e.size).sum();
    let max = entries.first().map_or(0, |e| e.size);
    println!("{}  total: {}\n", path.display(), human(total));
    for e in entries.iter().take(limit) {
        println!("{:>11}  {}  {}", human(e.size), bar(e.size, max), e.name);
    }
    if skipped > 0 {
        eprintln!("\n{skipped} unreadable entries (skipped)");
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> impl Iterator<Item = String> {
        a.iter().map(|s| s.to_string()).collect::<Vec<_>>().into_iter()
    }

    #[test]
    fn formats_sizes() {
        assert_eq!(human(512), "512 B");
        assert_eq!(human(1536), "1.5 KiB");
        assert_eq!(human(1024 * 1024), "1.0 MiB");
    }

    #[test]
    fn parses_arguments() {
        let (path, n) = parse(args(&["src", "-n", "3"])).unwrap().unwrap();
        assert_eq!((path, n), (PathBuf::from("src"), 3));
        assert!(parse(args(&["-n", "x"])).is_err());
        assert!(parse(args(&["--help"])).unwrap().is_none());
    }

    #[test]
    fn scans_and_sorts() {
        let dir = env::temp_dir().join(format!("diskhog-test-{}", std::process::id()));
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("small"), [0u8; 10]).unwrap();
        fs::write(dir.join("sub/big"), [0u8; 100]).unwrap();

        let entries = scan(&dir, &mut 0).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(entries[0].name, "sub/");
        assert_eq!(entries[0].size, 100);
        assert_eq!(entries[1].size, 10);
    }
}

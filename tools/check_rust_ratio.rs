//! Enforce the repository's Rust source-code share without third-party tools.
//!
//! The metric counts non-empty lines in tracked implementation source files.
//! Documentation, manifests, CI YAML, generated output, and lockfiles are
//! intentionally excluded. Rust is the numerator; all recognized source
//! languages and assembly are the denominator.

use std::path::Path;
use std::process::Command;

fn is_source(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|value| value.to_str()),
        Some(
            "rs" | "asm" | "s" | "S" | "c" | "h" | "cc" | "cpp" | "hpp"
                | "py" | "sh" | "js" | "jsx" | "ts" | "tsx" | "go" | "java"
                | "cs" | "rb" | "php" | "lua" | "swift" | "kt" | "kts"
                | "zig" | "pl" | "pm" | "r" | "m" | "mm"
        )
    )
}

fn non_empty_lines(bytes: &[u8]) -> u64 {
    String::from_utf8_lossy(bytes)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count() as u64
}

fn main() {
    let output = Command::new("git")
        .args(["ls-files", "-z"])
        .output()
        .expect("failed to execute git ls-files");
    if !output.status.success() {
        eprintln!("Rust ratio check: git ls-files failed");
        std::process::exit(2);
    }

    let mut rust_lines = 0u64;
    let mut total_lines = 0u64;
    let mut files = 0u64;

    for raw_path in output.stdout.split(|byte| *byte == 0).filter(|part| !part.is_empty()) {
        let path = Path::new(std::ffi::OsStr::from_bytes(raw_path));
        if !is_source(path) {
            continue;
        }
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                eprintln!("Rust ratio check: cannot read {}: {error}", path.display());
                std::process::exit(2);
            }
        };
        let lines = non_empty_lines(&bytes);
        total_lines += lines;
        files += 1;
        if path.extension().and_then(|value| value.to_str()) == Some("rs") {
            rust_lines += lines;
        }
    }

    if total_lines == 0 {
        eprintln!("Rust ratio check: no tracked source lines found");
        std::process::exit(2);
    }

    let percent = rust_lines as f64 * 100.0 / total_lines as f64;
    println!(
        "Rust source share: {rust_lines}/{total_lines} non-empty lines ({percent:.2}%) across {files} tracked source files"
    );

    if percent < 80.0 || percent > 100.0 {
        eprintln!("Rust source share must be between 80% and 100% (inclusive)");
        std::process::exit(1);
    }
}

#[cfg(unix)]
use std::os::unix::ffi::OsStrExt;

#[cfg(not(unix))]
compile_error!("The repository ratio checker currently requires a Unix CI host.");

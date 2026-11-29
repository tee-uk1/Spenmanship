use std::path::{Path, PathBuf};

fn main() {
    copy_llama_dlls();
    tauri_build::build()
}

/// llama.cpp is built as DLLs (see Cargo.toml). Put them next to the programs
/// cargo builds (the app, examples, tests) so Windows can find them.
///
/// llama-cpp-sys-2 tries to do this itself, but its file pattern expects
/// "lib*.dll" names and misses the real ones (llama.dll, ggml*.dll) on Windows.
fn copy_llama_dlls() {
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    // OUT_DIR = target/<profile>/build/<pkg>[/<hash>]/out
    let profile = std::env::var("PROFILE").unwrap_or_default();
    let Some(profile_dir) = out_dir
        .ancestors()
        .find(|p| p.file_name().is_some_and(|n| n == profile.as_str()) && p.join("build").is_dir())
    else {
        println!("cargo:warning=build.rs: no target profile folder above {}", out_dir.display());
        return;
    };
    let Some(bin) = newest_llama_bin(&profile_dir.join("build")) else {
        println!("cargo:warning=llama.cpp DLLs not found; the AI tidy-up won't load");
        return;
    };
    println!("cargo:rerun-if-changed={}", bin.join("llama.dll").display());
    let targets = [profile_dir.to_path_buf(), profile_dir.join("deps"), profile_dir.join("examples")];
    for entry in std::fs::read_dir(&bin).into_iter().flatten().flatten() {
        let src = entry.path();
        if src.extension().is_some_and(|e| e.eq_ignore_ascii_case("dll")) {
            for dir in &targets {
                if dir.is_dir() {
                    let _ = std::fs::copy(&src, dir.join(entry.file_name()));
                }
            }
        }
    }
}

/// The most recently built `.../llama-cpp-sys-2.../out/bin` folder.
fn newest_llama_bin(build_dir: &Path) -> Option<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![(build_dir.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        let bin = dir.join("out").join("bin");
        if dir.to_string_lossy().contains("llama-cpp-sys-2") && bin.join("llama.dll").is_file() {
            found.push(bin);
            continue;
        }
        if depth < 2 {
            for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                if e.path().is_dir() {
                    stack.push((e.path(), depth + 1));
                }
            }
        }
    }
    found.into_iter().max_by_key(|b| std::fs::metadata(b.join("llama.dll")).and_then(|m| m.modified()).ok())
}

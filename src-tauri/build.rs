fn main() {
    let mobile = std::path::Path::new("../dist-mobile");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo OUT_DIR"));
    println!("cargo:rerun-if-changed={}", mobile.display());
    println!("cargo:rerun-if-changed=../branding/acc-icon.ico");
    println!("cargo:rerun-if-changed=../branding/acc-icon.png");
    let mut assets = Vec::new();
    collect_assets(mobile, mobile, &out, &mut assets);
    assets.sort();
    let source = format!("pub(super) fn asset(path: &str) -> Option<(&'static str, &'static [u8])> {{\nmatch path {{\n{}\n_ => None,\n}}\n}}", assets.join("\n"));
    std::fs::write(out.join("connect_assets.rs"), source).expect("write embedded mobile assets");
    tauri_build::build();
}

fn collect_assets(
    root: &std::path::Path,
    dir: &std::path::Path,
    out: &std::path::Path,
    assets: &mut Vec<String>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let file = entry.path();
        if kind.is_dir() {
            collect_assets(root, &file, out, assets);
        } else if kind.is_file() {
            let mime = match file.extension().and_then(std::ffi::OsStr::to_str) {
                Some("html") => "text/html; charset=utf-8",
                Some("js") => "text/javascript; charset=utf-8",
                Some("css") => "text/css; charset=utf-8",
                Some("woff2") => "font/woff2",
                Some("png") => "image/png",
                Some("webmanifest") => "application/manifest+json",
                _ => continue,
            };
            let relative = file
                .strip_prefix(root)
                .expect("asset path under root")
                .to_string_lossy()
                .replace('\\', "/");
            let url = if relative == "index.html" {
                "/".to_owned()
            } else {
                format!("/{relative}")
            };
            let embedded = format!("connect-asset-{}", assets.len());
            std::fs::copy(file, out.join(&embedded)).expect("stage generated mobile asset");
            assets.push(format!(
                "{url:?} => Some(({mime:?}, include_bytes!({embedded:?}))),"
            ));
        }
    }
}

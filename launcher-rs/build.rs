fn main() {
    println!("cargo:rerun-if-changed=../assets/noexcuse.ico");
    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        let icon_path = "../assets/noexcuse.ico";
        if std::path::Path::new(icon_path).exists() {
            res.set_icon(icon_path);
        }
        res.set("ProductName", "NoExcuse Launcher");
        res.set("FileDescription", "NoExcuse Launcher (Native Rust)");
        res.set("LegalCopyright", "Copyright (c) 2026 versodv");
        if let Err(e) = res.compile() {
            println!("cargo:warning=winres resource compilation failed: {e}");
        }
    }
}

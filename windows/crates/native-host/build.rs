fn main() {
    #[cfg(windows)]
    {
        let icon = std::path::Path::new("assets/icon.ico");
        if icon.exists() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/icon.ico");
            res.set("ProductName", "YouTube Video Downloader");
            res.set(
                "FileDescription",
                "YouTube Video Downloader Native Messaging Host",
            );
            if let Err(e) = res.compile() {
                println!("cargo:warning=winresource failed: {e}");
            }
        }
        println!("cargo:rerun-if-changed=assets/icon.ico");
    }
}

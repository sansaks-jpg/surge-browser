fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winres::WindowsResource::new();
        if std::path::Path::new("assets/surge.ico").exists() {
            res.set_icon("assets/surge.ico");
        } else if std::path::Path::new("assets/madify.ico").exists() {
            res.set_icon("assets/madify.ico");
        }
        res.set("ProductName", "Surge");
        res.set("FileDescription", "Surge Browser");
        res.set("FileVersion", "1.0.0.0");
        res.set("ProductVersion", "1.0.0.0");
        let _ = res.compile();
    }
}

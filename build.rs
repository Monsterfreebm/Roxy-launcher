fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "Roxy Launcher");
        res.set("FileDescription", "Roxy Launcher");
        let _ = res.compile();
    }
}

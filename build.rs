fn main() {
    // Embed the app icon into ferrox.exe (Windows only).
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/ferrox.ico");
        res.set("ProductName", "Ferrox");
        res.set("FileDescription", "Ferrox browser");
        if let Err(e) = res.compile() {
            // Don't fail the whole build if the resource compiler is missing.
            println!("cargo:warning=could not embed icon: {e}");
        }
    }
}

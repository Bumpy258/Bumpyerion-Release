fn main() {
    // Embed the app icon and name into bumpyerion.exe (Windows only).
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/ferrox.ico");
        res.set("ProductName", "Bumpyerion");
        res.set("FileDescription", "Bumpyerion");
        res.set("InternalName", "Bumpyerion");
        res.set("OriginalFilename", "bumpyerion.exe");
        res.set("CompanyName", "Bumpy258");
        if let Err(e) = res.compile() {
            // Don't fail the whole build if the resource compiler is missing.
            println!("cargo:warning=could not embed icon: {e}");
        }
    }
}

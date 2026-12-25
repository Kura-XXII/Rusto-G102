fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/Rusto G102.ico")
            .set("ProductName", "Rusto G102")
            .set("FileDescription", "Control Your Logitech G102, Your Way.")
            .set("CompanyName", "KuraXXI")
            .set("OriginalFilename", "rusto_g102.exe");
        if let Err(err) = res.compile() {
            println!("cargo:warning=Could not embed Windows icon/resources: {err}");
        }
    }
}

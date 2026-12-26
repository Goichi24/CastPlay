fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "CastPlay");
        res.set(
            "FileDescription",
            "CastPlay - Wireless Screen Mirroring for Windows 11",
        );
        res.set("CompanyName", "By.Goichi24");
        res.set("LegalCopyright", "Copyright (C) 2026 By.Goichi24");
        res.set("OriginalFilename", "CastPlay.exe");
        res.set("InternalName", "CastPlay");
        res.set("ProductVersion", "1.6.55.0");
        res.set("FileVersion", "1.6.55.0");
        res.set_version_info(
            winresource::VersionInfo::PRODUCTVERSION,
            0x0001_0006_0037_0000,
        );
        res.set_version_info(
            winresource::VersionInfo::FILEVERSION,
            0x0001_0006_0037_0000,
        );

        if let Err(err) = res.compile() {
            panic!("Failed to compile Windows application icon & version metadata: {err}");
        }
    }
}

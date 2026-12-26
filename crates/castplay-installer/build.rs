fn main() {
    println!("cargo:rerun-if-changed=../../assets/icon.ico");
    println!("cargo:rerun-if-changed=../../assets/castplay-logo.png");
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/icon.ico");
        res.set("ProductName", "CastPlay Installer");
        res.set("FileDescription", "CastPlay One-Click Web Installer");
        res.set("CompanyName", "By.Goichi24");
        res.set("LegalCopyright", "Copyright (C) 2026 By.Goichi24");
        res.set("OriginalFilename", "CastPlaySetup.exe");
        res.set("InternalName", "CastPlaySetup");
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

        // Explicit `asInvoker` manifest prevents Windows Installer Detection heuristics
        // from prompting UAC on `CastPlaySetup.exe` and `Update.exe`, and enables Per-Monitor V2 DPI.
        res.set_manifest(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="1.6.55.0" processorArchitecture="amd64" name="By.Goichi24.CastPlay.Installer" type="win32"/>
  <description>CastPlay One-Click Web Installer</description>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>
"#,
        );

        if let Err(err) = res.compile() {
            panic!("Failed to compile CastPlay Installer Windows resources: {err}");
        }
    }
}

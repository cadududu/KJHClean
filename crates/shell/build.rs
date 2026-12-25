//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    println!("cargo:rerun-if-changed=res");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/kjh-clean.ico").set_manifest_file("res/kjh-clean.manifest");
    for (k, v) in [
        ("ProductName", "KJH Clean"),
        ("CompanyName", "KJH Clean (github.com/carlosealmeida-byte/KJHClean)"),
        ("FileDescription", "KJH Clean - barra para Windows 11"),
        ("InternalName", "kjh-clean"),
        ("OriginalFilename", "kjh-clean.exe"),
        ("LegalCopyright", "GPL-3.0. Based on Smooth, by the Smooth contributors (github.com/fursonek/smooth)"),
    ] {
        r.set(k, v);
    }
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}

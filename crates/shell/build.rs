//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    println!("cargo:rerun-if-changed=res");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/winbar.ico")
        .set_manifest_file("res/winbar.manifest")
        .set("ProductName", "Winbar")
        .set("FileDescription", "Winbar")
        .set("CompanyName", "Smooth contributors")
        .set("OriginalFilename", "winbar.exe")
        .set("InternalName", "winbar")
        .set("LegalCopyright", "Smooth contributors, GPL-3.0");
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}

// Tanam ikon aplikasi ke `cetakin.exe` agar ikon di desktop, Start Menu,
// taskbar, dan shortcut Windows memakai logo Cetakin (`assets/cetakin.ico`).
fn main() {
    println!("cargo:rerun-if-changed=assets/cetakin.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/cetakin.ico");
        res.set("ProductName", "cetakin.");
        res.set("FileDescription", "cetakin. - cetak foto & konversi dokumen");
        res.set("LegalCopyright", "MIT");
        res.compile()
            .expect("gagal menanam ikon Windows ke executable");
    }
}

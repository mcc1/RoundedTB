//! Gives roundedtb.exe its icon and the details Explorer and Task Manager show.

fn main() {
    println!("cargo:rerun-if-changed=assets/RoundedTB.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/RoundedTB.ico");
    res.set("ProductName", "RoundedTB");
    res.set("FileDescription", "RoundedTB");
    res.set("LegalCopyright", "GPL-3.0");
    res.compile().expect("the Windows resource compiles (needs rc.exe from the Windows SDK)");
}

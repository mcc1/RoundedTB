fn main() {
    // Fluent is Slint's Windows 11 look.
    let config = slint_build::CompilerConfiguration::new().with_style("fluent".into());
    slint_build::compile_with_config("ui/settings.slint", config).expect("ui/settings.slint compiles");

    // The icon and the details Explorer and Task Manager show.
    println!("cargo:rerun-if-changed=../assets/RoundedTB.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../assets/RoundedTB.ico");
        res.set("ProductName", "RoundedTB");
        res.set("FileDescription", "RoundedTB settings");
        res.set("LegalCopyright", "GPL-3.0");
        res.compile().expect("the Windows resource compiles (needs rc.exe from the Windows SDK)");
    }
}

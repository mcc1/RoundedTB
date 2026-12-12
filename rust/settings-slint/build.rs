fn main() {
    // Fluent is Slint's Windows 11 look.
    let config = slint_build::CompilerConfiguration::new().with_style("fluent".into());
    slint_build::compile_with_config("ui/settings.slint", config).expect("ui/settings.slint compiles");
}

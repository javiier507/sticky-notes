fn main() {
    let config = slint_build::CompilerConfiguration::new()
        .with_style("fluent-light".into())
        .with_debug_info(std::env::var("PROFILE").as_deref() != Ok("release"));
    slint_build::compile_with_config("app-window.slint", config)
        .expect("Could not compile the interface");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_windows_resources();
    }
}

/// Executable icon shown by Explorer, shortcuts and the taskbar, plus the
/// version details shown in the file's Properties dialog.
fn embed_windows_resources() {
    const ICON: &str = "assets/icons/sticky-notes.ico";
    println!("cargo:rerun-if-changed={ICON}");
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon(ICON)
        .set("ProductName", "Sticky Notes")
        .set("FileDescription", "Sticky Notes");
    if let Err(error) = resource.compile() {
        // A cross build without a resource compiler still produces a working
        // executable; it just lacks the icon. A native Windows build must not.
        if cfg!(windows) {
            panic!("Could not embed the Windows icon resource: {error}");
        }
        println!(
            "cargo:warning=The Windows icon was not embedded ({error}). Install mingw-w64 binutils (windres) to include it."
        );
    }
}

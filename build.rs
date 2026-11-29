fn main() {
    let config = slint_build::CompilerConfiguration::new().with_style("fluent-light".into());
    slint_build::compile_with_config("app-window.slint", config)
        .expect("Could not compile the interface");
}

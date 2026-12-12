fn main() {
    slint_build::compile_with_config(
        "ui/app.slint",
        slint_build::CompilerConfiguration::new().with_style("fluent".into()),
    )
    .expect("Slint arayüzü derlenemedi");

    // Windows kaynakları: uygulama simgesi, sürüm bilgisi ve yönetici manifesti.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/silgi.rc");
        println!("cargo:rerun-if-changed=assets/silgi.manifest");
        println!("cargo:rerun-if-changed=assets/silgi.ico");
        embed_resource::compile("assets/silgi.rc", embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
}

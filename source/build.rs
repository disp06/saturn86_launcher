fn main() {
    println!("cargo:rerun-if-changed=assets/saturn86.rc");
    println!("cargo:rerun-if-changed=assets/saturn86.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("assets/saturn86.rc", embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
}

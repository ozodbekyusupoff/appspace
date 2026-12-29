//! `.exe` ga ikonka, versiya va Windows manifestini joylaydi.

fn main() {
    println!("cargo:rerun-if-changed=res");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        embed_resource::compile_for("res/app.rc", ["AppSpace"], embed_resource::NONE)
            .manifest_required()
            .expect("Windows resurslari");
    }
}

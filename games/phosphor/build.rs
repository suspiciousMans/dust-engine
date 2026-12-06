fn main() {
    println!("cargo:rerun-if-changed=assets/phosphor.ico");
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }
    let icon = std::path::Path::new("assets/phosphor.ico");
    if !icon.exists() {
        println!("cargo:warning=no assets/phosphor.ico; the executable will use the default icon");
        return;
    }
    let mut res = winres::WindowsResource::new();
    res.set_icon("assets/phosphor.ico");
    if let Err(err) = res.compile() {
        println!("cargo:warning=failed to embed phosphor.ico: {err}");
    }
}

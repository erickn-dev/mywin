use embed_manifest::{embed_manifest, new_manifest};

// O manifesto declara Windows 8+ (exigido para janelas-filhas em camadas, usadas no
// wallpaper) e DPI por monitor.
fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        embed_manifest(new_manifest("MyWin.Desktop")).expect("manifesto");
    }
    println!("cargo:rerun-if-changed=build.rs");
}

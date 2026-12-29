//! Writes the DHC OS theme starter kit:
//! `cargo run -p c2-formats --features ui-theme --example ui_theme_template -- [DIR]`
//! (`DIR` defaults to `themes/template` under the current folder).

use std::path::PathBuf;

fn main() -> std::io::Result<()> {
    let dir = std::env::args_os()
        .nth(1)
        .map_or_else(|| PathBuf::from("themes/template"), PathBuf::from);
    c2_formats::ui_theme::template::write_template(&dir)?;
    println!("wrote {}", dir.display());
    Ok(())
}

//! Gives the program its icon. `icon.png` and `icon.ico` are rendered from `icon.svg`.

fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    winresource::WindowsResource::new()
        .set_icon("assets/icon.ico")
        .compile()
}

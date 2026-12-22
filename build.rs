fn main() {
    println!("cargo::rerun-if-changed=assets/symbol.ico");
    println!("cargo::rerun-if-changed=Cargo.toml");
    #[cfg(windows)]
    winresource::WindowsResource::new().set_icon("assets/symbol.ico").compile().expect("Programmsymbol");
}

fn main() {
    match std::env::var("CARGO_CFG_TARGET_OS").unwrap().as_str() {
        "linux" => println!("cargo:rustc-cdylib-link-arg=-Wl,-soname,libkfind_abi1.so"),
        "macos" => {
            println!("cargo:rustc-cdylib-link-arg=-Wl,-install_name,@rpath/libkfind_abi1.dylib")
        }
        _ => {}
    }
}

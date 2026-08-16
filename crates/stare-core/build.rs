fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/stare_ffi.cpp");

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../STARE");
    let include_dir = root.join("include");
    let build_dir = root.join("build/src");

    if !build_dir.join("libSTARE.a").exists() {
        panic!("Expected STARE static library at {}. Build the C++ library first.", build_dir.display());
    }

    cc::Build::new()
        .cpp(true)
        .file("src/stare_ffi.cpp")
        .include(include_dir)
        .include(root.join("build/include"))
        .flag_if_supported("-std=c++17")
        .compile("stare_ffi");

    println!("cargo:rustc-link-search=native={}", build_dir.display());
    println!("cargo:rustc-link-lib=static=STARE");
    println!("cargo:rustc-link-lib=dylib=stdc++");
}

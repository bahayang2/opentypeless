fn main() {
    let prompts = std::path::Path::new("../prompts.zh-TW.txt");
    println!("cargo:rerun-if-changed={}", prompts.display());
    let out_dir = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let executable_dir = out_dir.ancestors().nth(3).unwrap();
    std::fs::copy(prompts, executable_dir.join("prompts.zh-TW.txt"))
        .expect("無法將外部提示詞檔案複製到執行檔目錄");
    #[cfg(target_os = "macos")]
    println!("cargo:rustc-link-lib=framework=Speech");

    #[cfg(target_os = "windows")]
    println!(
        "cargo:rustc-link-arg=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
    );

    tauri_build::build()
}

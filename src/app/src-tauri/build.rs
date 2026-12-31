fn main() {
    // Giao diện được build ra ngoài OneDrive, xem app/ui/build.mjs.
    println!(r"cargo:rerun-if-changed=C:/temp_build/framelab-ui/dist");
    // Chỉ nạp DLL của Windows từ System32, không từ thư mục của chương trình, nơi phần mềm khác thường ghi được.
    // advapi32 nạp trễ: xem framelab_io::system::guard.
    for arg in ["/DEPENDENTLOADFLAG:0x800", "/DELAYLOAD:advapi32.dll", "delayimp.lib"] {
        println!("cargo:rustc-link-arg-bins={arg}");
    }
    tauri_build::build()
}

fn main() {
    // Máy khác có thể chưa cài Visual C++ Redistributable.
    static_vcruntime::metabuild();
    // Chỉ nạp DLL của Windows từ System32, không từ thư mục của chương trình, nơi phần mềm khác thường ghi được.
    // advapi32 nạp trễ: xem framelab_io::system::guard.
    #[cfg(windows)]
    for arg in ["/DEPENDENTLOADFLAG:0x800", "/DELAYLOAD:advapi32.dll", "delayimp.lib"] {
        println!("cargo:rustc-link-arg-bins={arg}");
    }
}

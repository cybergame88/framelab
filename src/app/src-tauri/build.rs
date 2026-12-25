fn main() {
    // Giao diện được build ra ngoài OneDrive, xem app/ui/build.mjs.
    println!(r"cargo:rerun-if-changed=C:/temp_build/framelab-ui/dist");
    tauri_build::build()
}

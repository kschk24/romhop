//! Icon and version info of the Windows programs.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../docs/design/icon.ico");
    // Not `cfg`: that is the system this script runs on.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    for (program, description) in [("romhop", "romhop"), ("romhop-console", "romhop command line")] {
        winresource::WindowsResource::new()
            // GPUI takes the window icon from the default id, 1.
            .set_icon("../../docs/design/icon.ico")
            .set("ProductName", "romhop")
            // The name Task Manager shows.
            .set("FileDescription", description)
            .compile_for(program)
            .expect("Windows resources");
    }
}

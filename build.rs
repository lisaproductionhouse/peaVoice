//! Windows: nhúng logo vào peaVoice.exe. winresource đặt icon ở resource ID 1,
//! đúng chỗ GPUI lấy icon cho cửa sổ và taskbar; Explorer cũng dùng icon này.

fn main() {
    println!("cargo:rerun-if-changed=assets/peaVoice.ico");
    // build.rs chạy trên máy build, nên xét hệ điều hành đích qua biến của Cargo.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("assets/peaVoice.ico")
        .set("ProductName", "peaVoice")
        .set("FileDescription", "peaVoice");
    if let Err(error) = resource.compile() {
        println!("cargo:warning=peaVoice.exe chưa có icon: {error}");
    }
}

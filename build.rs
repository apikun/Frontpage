//! Build script: embeds the application icon and version info into the
//! Windows executable (no-op on other platforms).
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icons/app.ico");
        if let Err(e) = res.compile() {
            eprintln!("warning: could not embed Windows icon resource: {e}");
        }
    }
}

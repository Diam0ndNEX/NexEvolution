//! Gives the exe its icon and the name that the Task Manager shows. Only builds for Windows need it.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico").set("FileDescription", "NexEvolution").set("ProductName", "NexEvolution");
        // Without the tools for it, the game still works, only without an icon.
        if let Err(e) = res.compile() {
            println!("cargo:warning=The exe gets no icon: {e}");
        }
    }
}

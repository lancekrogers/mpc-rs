//! Puts the icon and the name into mpc-rs.exe. Other systems take the icon elsewhere.

fn main() {
    println!("cargo:rerun-if-changed=../../assets/icons/mpc-rs.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let made = winresource::WindowsResource::new()
        .set_icon("../../assets/icons/mpc-rs.ico")
        .set("ProductName", "mpc-rs")
        .set("FileDescription", "mpc-rs")
        .compile();
    if let Err(e) = made {
        println!("cargo:warning=mpc-rs.exe gets no icon: {e}");
    }
}

fn main() {
    slint_build::compile("ui/app.slint").expect("Slint UI compiles");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../../assets/walker.ico");
        res.set("ProductName", "Walker");
        res.set("FileDescription", "Walker — time tracking for the Timesheet system");
        res.compile().expect("Windows resources compile");
    }
}

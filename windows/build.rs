fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("resources/icon.ico");
        resource.set("ProductName", "Раскладка");
        resource.set("FileDescription", "Раскладка — исправление раскладки клавиатуры");
        resource.set("OriginalFilename", "Raskladka.exe");
        if let Err(error) = resource.compile() {
            println!("cargo:warning=не удалось встроить иконку: {error}");
        }
    }
}

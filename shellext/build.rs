fn main() {
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        let mut res = winresource::WindowsResource::new();
        res.set("ProductName", "Oxytools");
        res.set("FileDescription", "Oxytools context menu");
        res.compile().unwrap();
    }
}

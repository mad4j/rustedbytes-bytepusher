fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=resources/icon.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("resources/icon.ico");
        res.compile()
            .expect("failed to embed Windows icon resource");
    }
}

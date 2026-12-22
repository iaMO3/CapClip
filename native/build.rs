fn main() {
    #[cfg(windows)]
    {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("../src/Filee.App/Assets/Icons/capclip.ico");
        resource.set("ProductName", "CapClip");
        resource.set("CompanyName", "MO3");
        resource.set("FileDescription", "CapClip native clip editor by MO3");
        resource.set("LegalCopyright", "Copyright MO3 and Filee contributors");
        resource.compile().expect("compile Windows resources");
    }
}

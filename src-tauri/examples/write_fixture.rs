use std::fs::{self, File};
use std::path::PathBuf;

use mdictlib::{MddBuilder, MdxBuilder};

fn main() {
    let dir = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("fixtures"));
    fs::create_dir_all(&dir).expect("create fixture directory");

    let mdx_path = dir.join("sample.mdx");
    let mdd_path = dir.join("sample.mdd");

    let mut mdx = MdxBuilder::new();
    mdx.header_attribute("Title", "Sample Dictionary").unwrap();
    mdx.header_attribute("StyleSheet", "1\r\n<i>\r\n</i>").unwrap();
    mdx.add_entry("color", "@@@LINK=colour").unwrap();
    mdx.add_entry(
        "colour",
        "`1`a shade`1`<p>See also <a href=\"entry://plain\">plain</a>.</p><img src=\"pic.png\" alt=\"dot\"><link rel=\"stylesheet\" href=\"style.css\">",
    )
    .unwrap();
    mdx.add_entry("plain", "just text").unwrap();
    mdx.add_entry("hello", "<p>a greeting</p>").unwrap();
    mdx.finish(File::create(&mdx_path).unwrap()).unwrap();

    let png = [
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 48, 0, 0, 0, 48, 8,
        6, 0, 0, 0, 87, 2, 249, 135, 0, 0, 0, 1, 115, 82, 71, 66, 0, 174, 206, 28, 233, 0, 0, 0, 4,
        103, 65, 77, 65, 0, 0, 177, 143, 11, 252, 97, 5, 0, 0, 0, 9, 112, 72, 89, 115, 0, 0, 14,
        195, 0, 0, 14, 195, 1, 199, 111, 168, 100, 0, 0, 0, 83, 73, 68, 65, 84, 104, 67, 237, 207,
        49, 13, 0, 32, 0, 192, 48, 28, 96, 20, 139, 104, 131, 31, 3, 11, 73, 143, 62, 251, 54, 230,
        218, 231, 103, 227, 13, 191, 49, 80, 51, 80, 51, 80, 51, 80, 51, 80, 51, 80, 51, 80, 51, 80,
        51, 80, 51, 80, 51, 80, 51, 80, 51, 80, 51, 80, 51, 80, 51, 80, 51, 80, 51, 80, 51, 80, 51,
        80, 51, 80, 51, 80, 51, 80, 187, 154, 45, 240, 30, 4, 84, 97, 237, 0, 0, 0, 0, 73, 69, 78,
        68, 174, 66, 96, 130,
    ];
    let mut mdd = MddBuilder::new();
    mdd.header_attribute("Title", "Sample Resources").unwrap();
    mdd.add_resource("\\pic.png", &png).unwrap();
    mdd.add_resource("\\style.css", b"body{background:#fff8e8;} i{color:#0f6cbd;}")
        .unwrap();
    mdd.finish(File::create(&mdd_path).unwrap()).unwrap();

    println!("{}", mdx_path.display());
    println!("{}", mdd_path.display());
}

//! Compiles `src/vulkan.c` for builds with GPU support on Windows and Linux, so that they also
//! start on a PC without Vulkan.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rustc-check-cfg=cfg(vulkan_at_run_time)");
    #[cfg(feature = "vulkan")]
    vulkan();
}

#[cfg(feature = "vulkan")]
fn vulkan() {
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if os != "windows" && os != "linux" {
        return;
    }
    println!("cargo:rerun-if-changed=src/vulkan.c");
    println!("cargo:rerun-if-env-changed=VULKAN_SDK");
    println!("cargo:rustc-cfg=vulkan_at_run_time");
    let mut build = cc::Build::new();
    // Where whisper.cpp takes the headers from. On Linux they may be the system's.
    if let Some(sdk) = std::env::var_os("VULKAN_SDK") {
        let dir = if os == "windows" {
            "Include"
        } else {
            "include"
        };
        build.include(std::path::Path::new(&sdk).join(dir));
    }
    build.file("src/vulkan.c").compile("sd_vulkan");
}

fn main() {
    let files = [
        "swecl.c",
        "swedate.c",
        "swehel.c",
        "swehouse.c",
        "swejpl.c",
        "swemmoon.c",
        "swemplan.c",
        "sweph.c",
        "swephlib.c",
    ];
    let mut build = cc::Build::new();
    // One global state (as on macOS) instead of per-thread state: callers serialise
    // access with a mutex, and per-thread state would silently lose the ephemeris
    // path in threads other than the one that set it.
    build.include("csrc").define("TLSOFF", None).warnings(false).opt_level(2);
    for f in files {
        build.file(format!("csrc/{f}"));
        println!("cargo:rerun-if-changed=csrc/{f}");
    }
    build.compile("swe");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        println!("cargo:rustc-link-lib=m");
    }
}

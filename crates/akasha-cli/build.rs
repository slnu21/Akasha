//! VC++ 런타임(vcruntime140.dll)을 exe 안에 묶는다 — VC++ 재배포 패키지가 없는 새 PC에서도 실행되게.
//! UCRT 는 Windows 10+ 기본 구성이라 동적으로 둔다. 앱(akasha-app)은 tauri-build 가 같은 일을 한다.

fn main() {
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    if !msvc {
        return;
    }
    // Rust 가 기본으로 거는 동적 런타임 대신 정적 vcruntime + 동적 UCRT.
    for lib in ["libvcruntimed.lib", "vcruntime.lib", "vcruntimed.lib", "libcmtd.lib", "msvcrt.lib", "msvcrtd.lib", "libucrt.lib", "libucrtd.lib"] {
        println!("cargo:rustc-link-arg=/NODEFAULTLIB:{lib}");
    }
    for lib in ["libcmt.lib", "libvcruntime.lib", "ucrt.lib"] {
        println!("cargo:rustc-link-arg=/DEFAULTLIB:{lib}");
    }
    println!("cargo:rerun-if-changed=build.rs");
}

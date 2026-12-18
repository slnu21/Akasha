// 배포 빌드에서 콘솔 창이 따로 뜨지 않게
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // 창 없이 데이터 읽기만 확인하는 게이트(훅·셸에서 실행)
    if std::env::args().any(|a| a == "--selftest") {
        std::process::exit(akasha_app_lib::selftest());
    }
    akasha_app_lib::run()
}

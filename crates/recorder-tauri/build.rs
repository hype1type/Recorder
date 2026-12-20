fn main() {
    // 前端产物是编译期内嵌的（tauri.conf.json 的 build.frontendDist）。
    // 不盯着它的话，只改 ui/ 再 cargo build 会拿到旧的内嵌 dist。
    println!("cargo:rerun-if-changed=../../ui/dist");
    println!("cargo:rerun-if-changed=../../ui/dist/index.html");
    // 图标在编译期嵌入 exe 资源，换图标后必须触发重新编译。
    println!("cargo:rerun-if-changed=icons/app.ico");
    tauri_build::build()
}
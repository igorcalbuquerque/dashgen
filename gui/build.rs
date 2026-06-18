fn main() {
    // Reembute o frontend quando qualquer asset de `ui/` mudar. Sem isto, editar
    // só o conteúdo de `app.js`/`index.html` pode não disparar recompilação, e a
    // GUI segue servindo a versão antiga embutida no binário.
    for asset in ["ui/index.html", "ui/app.js", "ui/styles.css"] {
        println!("cargo:rerun-if-changed={asset}");
    }
    tauri_build::build();
}

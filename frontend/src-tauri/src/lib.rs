//! Demostración de amaSón para escritorio y Android.
//!
//! Solo muestra el frontend compilado con `demo-local`, que lleva dentro el backend simulado:
//! no se conecta a ningún servidor y no expone órdenes nativas a la página.

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn ejecutar() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("no se ha podido abrir la demostración de amaSón");
}

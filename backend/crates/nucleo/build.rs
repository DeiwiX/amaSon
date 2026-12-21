//! Vuelve a compilar el crate cuando cambia una migración: `sqlx::migrate!` las mete en el
//! binario al compilar y, sin esto, una compilación incremental no ve los ficheros nuevos y el
//! servidor sale sin ellas (pasó al publicar el 21 dic 2026).

fn main() {
    println!("cargo:rerun-if-changed=migraciones");
}

//! Rebuilds the program when the built pages change, because it carries them inside.
fn main() {
    println!("cargo:rerun-if-changed=../frontend/out");
}

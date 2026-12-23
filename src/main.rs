//! The `notebook` binary. It will wire the layers together and open the
//! window; until there is a window, it only names its version.

fn main() {
    println!("notebook {}", env!("CARGO_PKG_VERSION"));
}

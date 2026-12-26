//! Has cargo rebuild the tile when a migration is added, renamed or removed.

fn main() {
    println!("cargo:rerun-if-changed=migrations");
}

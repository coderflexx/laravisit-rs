fn main() {
    // `migrations!` embeds the directory at compile time, and Cargo can't watch a directory
    // from a macro, so adding a migration file must rebuild the crate.
    println!("cargo::rerun-if-changed=database/migrations");
}

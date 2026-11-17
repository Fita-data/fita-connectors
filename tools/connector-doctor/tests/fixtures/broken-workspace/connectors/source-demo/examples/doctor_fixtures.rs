//! Writes a marker file into the fixture directory given as the first argument.

fn main() {
    let dir = std::env::args().nth(1).expect("usage: doctor_fixtures <dir>");
    std::fs::write(std::path::Path::new(&dir).join("ready.txt"), "synthetic").unwrap();
}

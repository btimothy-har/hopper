use hopper_host::terminals::KeysAsPressed;
use std::io::Read;

/// Says when the terminal hands keys on as they were pressed. Then it ends in the way it is told to, or waits for a
/// signal.
fn main() {
    let how = std::env::args().nth(1);
    let _keys = KeysAsPressed::here().expect("a terminal");
    println!("ready");
    match how.as_deref() {
        Some("return") => {}
        Some("panic") => panic!("on purpose"),
        _ => while std::io::stdin().read(&mut [0]).is_ok_and(|read| read > 0) {},
    }
}

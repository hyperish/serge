use hyve::prelude::*;
use serge::prelude::*;

fn main() {
    let level = signal(2_u8);
    let _ = ui! { Heading { level: level(), "Install" } };
}

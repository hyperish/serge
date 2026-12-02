use serge::prelude::*;

pub struct Status {
    pub name: String,
}

#[allow(non_snake_case)]
#[android::widget]
pub fn StatusWidget(state: Status) -> PlatformWidget {
    ui! { Row { Icon { "cube.fill" } Text { "{state.name}" } } }
}

fn main() {}

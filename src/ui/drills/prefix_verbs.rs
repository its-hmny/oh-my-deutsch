use gpui_kit::*;

use crate::practice::Drill;

pub struct PrefixVerbsDrill;

impl PrefixVerbsDrill {
    pub fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for PrefixVerbsDrill {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        super::coming_soon(Drill::PrefixVerbs, cx)
    }
}

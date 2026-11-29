use gpui_kit::*;

use crate::practice::Drill;

pub struct ArticlesDrill;

impl ArticlesDrill {
    pub fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for ArticlesDrill {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        super::coming_soon(Drill::Articles, cx)
    }
}

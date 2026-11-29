use gpui_kit::component::{ActiveTheme as _, IconName, group_box::GroupBox, h_flex, v_flex};
use gpui_kit::*;

use super::page;

/// The focused practice drills available alongside the lessons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drill {
    Articles,
    PrefixVerbs,
    IrregularVerbs,
}

impl Drill {
    pub const ALL: [Drill; 3] = [Drill::Articles, Drill::PrefixVerbs, Drill::IrregularVerbs];

    pub fn title(self) -> &'static str {
        match self {
            Drill::Articles => "Articles (der/die/das)",
            Drill::PrefixVerbs => "Prefix verbs → meaning",
            Drill::IrregularVerbs => "Irregular verbs (Präteritum / Perfekt)",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Drill::Articles => IconName::CaseSensitive,
            Drill::PrefixVerbs => IconName::Replace,
            Drill::IrregularVerbs => IconName::RefreshCw,
        }
    }
}

/// Placeholder list of drills; each entry will open its exercise later.
#[derive(IntoElement)]
pub struct DrillsPane;

impl RenderOnce for DrillsPane {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let entries = Drill::ALL.map(|drill| {
            h_flex().gap_3().child(drill.icon()).child(
                v_flex()
                    .child(div().font_weight(FontWeight::MEDIUM).child(drill.title()))
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child("Coming soon."),
                    ),
            )
        });

        page("Drills", "Quick, focused practice on tricky grammar.", cx)
            .child(GroupBox::new().title("Available drills").children(entries))
    }
}

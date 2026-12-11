use super::*;

fn text(text: &str) -> Inline {
    Inline::Text(text.into())
}

#[test]
fn maps_the_lesson_markdown() {
    let source = "## Explanation\n\n### sein\n\n*sein* is **irregular**,\njust learn it.\n\n\
        | German | English |\n|--------|---------|\n| ich **bin** | I am |\n\n\
        - one\n- two\n\n> **Tipp:** *ihr* has its own form.\n";
    let blocks = blocks(source).unwrap();
    assert_eq!(
        blocks,
        [
            Block::Heading { level: 2, content: vec![text("Explanation")] },
            Block::Heading { level: 3, content: vec![text("sein")] },
            Block::Paragraph {
                content: vec![
                    Inline::Emphasis { content: vec![text("sein")] },
                    text(" is "),
                    Inline::Strong { content: vec![text("irregular")] },
                    text(", just learn it."),
                ]
            },
            Block::Table {
                header: vec![vec![text("German")], vec![text("English")]],
                rows: vec![vec![vec![text("ich "), Inline::Strong { content: vec![text("bin")] }], vec![text("I am")]]],
            },
            Block::List {
                ordered: false,
                items: vec![
                    vec![Block::Paragraph { content: vec![text("one")] }],
                    vec![Block::Paragraph { content: vec![text("two")] }]
                ]
            },
            Block::Tip {
                content: vec![Block::Paragraph {
                    content: vec![Inline::Emphasis { content: vec![text("ihr")] }, text(" has its own form.")]
                }]
            },
        ]
    );
}

#[test]
fn keeps_hard_breaks() {
    let blocks = blocks("**Tom:** Hallo!  \n**Lena:** Hi!").unwrap();
    let Block::Paragraph { content } = &blocks[0] else { panic!("{blocks:?}") };
    assert_eq!(content[2], Inline::Break);
}

#[test]
fn rejects_other_markdown() {
    for source in [
        "# Title",
        "Some `code`.",
        "[a link](https://example.com)",
        "> **Achtung:** careful",
        "---",
        "<b>html</b>",
        "```\ncode\n```",
        "| a |\n|:--|\n| b |",
        "![img](a.png)",
    ] {
        let err = blocks(source).expect_err(source);
        assert!(err.contains("unsupported") || err.contains("callout") || err.contains("aligned"), "{source}: {err}");
    }
}

#[test]
fn quotes_a_text() {
    let blocks = blocks("> **Köln-Ehrenfeld:** Helle 3-Zi.-Whg.").unwrap();
    assert!(matches!(&blocks[..], [Block::Quote { .. }]), "{blocks:?}");
}

#[test]
fn parses_a_hint() {
    assert_eq!(
        hint("start with *Den Kaffee*").unwrap(),
        [text("start with "), Inline::Emphasis { content: vec![text("Den Kaffee")] }]
    );
    assert_eq!(hint("*sein*").unwrap(), [Inline::Emphasis { content: vec![text("sein")] }]);
    assert_eq!(hint("1. bis 5.").unwrap(), [text("1. bis 5.")]);
}

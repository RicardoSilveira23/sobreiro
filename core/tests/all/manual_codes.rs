//! The manual's "Error codes" section is written from the catalogue, between two markers in
//! `site/manual/index.html`. When the committed section differs from what the catalogue gives,
//! this test writes the right one and fails; run it again and it passes.
use sobreiro_core::diagnostics::catalogue::{ALL, ErrorCode, Level};

const START: &str = "<!-- error-codes:start -->";
const END: &str = "<!-- error-codes:end -->";

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The section for `codes`, in the manual's own pattern: one row each, the level as its label,
/// the code as its name, the cause as its text and the fix under it.
fn section(codes: &[&ErrorCode]) -> String {
    let mut out =
        String::from("  <section class=\"section\" id=\"codes\">\n    <h2>Error codes</h2>\n");
    for code in codes {
        let id = escape(code.code);
        out.push_str(&format!(
            "    <div class=\"row\" id=\"{id}\"><span class=\"k\">{}</span><span class=\"n\">{id}</span><p class=\"s\">{}</p>\n      <ul class=\"d\"><li>{}</li></ul></div>\n",
            escape(code.level.name()),
            escape(code.cause),
            escape(code.fix),
        ));
    }
    out.push_str("  </section>");
    out
}

/// The ids of the rows in a section, in order.
fn ids(text: &str) -> Vec<String> {
    text.split("<div class=\"row\" id=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .map(str::to_string)
        .collect()
}

fn page_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../site/manual/index.html")
}

#[test]
fn the_manual_lists_every_code_of_the_catalogue() {
    let path = page_path();
    let page = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    let start = page.find(START).expect("the start marker is missing") + START.len();
    let end = page.find(END).expect("the end marker is missing");
    assert!(start <= end, "the markers are the wrong way round");

    let wanted = format!("\n{}\n  ", section(ALL));
    let committed = &page[start..end];
    if committed == wanted {
        return;
    }

    let have = ids(committed);
    let missing: Vec<&str> = ALL
        .iter()
        .map(|code| code.code)
        .filter(|code| !have.iter().any(|id| id == code))
        .collect();
    let extra: Vec<&String> = have
        .iter()
        .filter(|id| !ALL.iter().any(|code| code.code == id.as_str()))
        .collect();
    let written = format!("{}{wanted}{}", &page[..start], &page[end..]);
    std::fs::write(&path, written).unwrap();
    panic!(
        "the manual's Error codes section was out of date (missing {missing:?}, not in the \
         catalogue {extra:?}); it is written now, so run the test again and commit \
         site/manual/index.html"
    );
}

#[test]
fn the_section_has_one_anchored_row_per_code() {
    let text = section(ALL);
    assert_eq!(
        ids(&text),
        ALL.iter().map(|code| code.code).collect::<Vec<_>>()
    );
}

#[test]
fn what_the_catalogue_says_is_escaped() {
    let tricky = ErrorCode {
        code: "X1\"9",
        level: Level::Warn,
        cause: "a <b> & c",
        fix: "say \"no\"",
    };
    let text = section(&[&tricky]);
    assert!(text.contains("a &lt;b&gt; &amp; c"));
    assert!(text.contains("say &quot;no&quot;"));
    assert!(text.contains("id=\"X1&quot;9\""));
    assert!(!text.contains("<b>"));
}

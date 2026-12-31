// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Markup as the applications write it, every name and figure invented.

use super::*;

/// A spreadsheet's cells, as LibreOffice Calc puts them on the clipboard.
const CALC: &str = r#"<!DOCTYPE html><html><head><meta http-equiv="content-type" content="text/html; charset=utf-8"/><title></title><style type="text/css">body,div,table,td{font-family:"Liberation Sans";font-size:x-small}</style></head>
<body><table cellspacing="0" border="0"><colgroup width="85"></colgroup><colgroup span="2" width="85"></colgroup>
<tr><td height="17" align="left"><b>Item</b></td><td align="left"><b>Hours</b></td><td align="left"><b>Total</b></td></tr>
<tr><td height="17" align="left">Plans | drawings</td><td align="right" sdval="3" sdnum="1036;">3</td><td align="right" sdval="150" sdnum="1036;0">150</td></tr>
<tr><td height="17" align="left">Visit</td><td align="right">1</td><td align="right"><br></td></tr>
</table></body></html>"#;

/// Excel's, between its marks, a cell over two columns.
const EXCEL: &str = "<html xmlns:o=\"urn:schemas-microsoft-com:office:office\"><head><style><!--td{padding:0}--></style></head><body link=blue><table border=0 cellpadding=0 style='border-collapse:collapse;width:144pt'><!--StartFragment--><col width=64><tr height=20 style='height:15.0pt'><td height=20 class=xl65 width=64>Month</td><td>Paid</td><td>Due</td></tr><tr height=20><td colspan=2 class=xl65>January</td><td align=right>40</td></tr><!--EndFragment--></table></body></html>";

/// Word's paragraphs that are a list, its mark in a span of its own.
const WORD: &str = "<html xmlns:o=\"urn:schemas-microsoft-com:office:office\" xmlns:w=\"urn:schemas-microsoft-com:office:word\"><body lang=FR><!--StartFragment--><p class=MsoNormal>To bring<b style='mso-bidi-font-weight:normal'> tomorrow</b>:<o:p></o:p></p><p class=MsoListParagraphCxSpFirst style='text-indent:-18.0pt;mso-list:l0 level1 lfo1'><![if !supportLists]><span style='font-family:Symbol'><span style='mso-list:Ignore'>·<span style='font:7.0pt \"Times New Roman\"'>&nbsp;&nbsp;&nbsp; </span></span></span><![endif]>The lease<o:p></o:p></p><p class=MsoListParagraphCxSpMiddle style='margin-left:72.0pt;mso-list:l0 level2 lfo1'><span style='mso-list:Ignore'>o<span>&nbsp;&nbsp;</span></span>its annex<o:p></o:p></p><p class=MsoListParagraphCxSpLast style='mso-list:l0 level1 lfo1'><span style='mso-list:Ignore'>·</span>The keys<o:p></o:p></p><!--EndFragment--></body></html>";

/// Google Docs', all of it in a `b` that is not bold, weights in the styles.
const DOCS: &str = r#"<meta charset='utf-8'><b style="font-weight:normal;" id="docs-internal-guid-0"><p dir="ltr" style="line-height:1.38;margin-top:0pt;margin-bottom:0pt;"><span style="font-size:11pt;font-weight:700;font-style:normal;text-decoration:none;white-space:pre-wrap;">Agenda</span><span style="font-size:11pt;font-weight:400;"> of the </span><span style="font-weight:400;font-style:italic;">meeting</span></p><ul style="margin-top:0;"><li dir="ltr" style="list-style-type:disc;font-weight:400;"><p dir="ltr" role="presentation"><span style="font-weight:400;">Accounts</span></p></li><ul><li dir="ltr"><p dir="ltr"><span>last year's</span></p></li></ul><li dir="ltr"><p dir="ltr"><span>Roof</span></p></li></ul></b><br class="Apple-interchange-newline">"#;

#[test]
fn a_spreadsheets_cells_are_a_table() {
    assert_eq!(pasted(CALC).unwrap(), "| Item | Hours | Total |\n|---|---:|---:|\n| Plans \\| drawings | 3 | 150 |\n| Visit | 1 |  |");
    assert_eq!(pasted(EXCEL).unwrap(), "| Month | Paid | Due |\n|---|---|---:|\n| January |  | 40 |");
}

#[test]
fn a_word_processors_lists_are_lists() {
    assert_eq!(pasted(WORD).unwrap(), "To bring **tomorrow**:\n\n- The lease\n  - its annex\n- The keys");
    assert_eq!(pasted(DOCS).unwrap(), "**Agenda** of the *meeting*\n\n- Accounts\n  - last year's\n- Roof");
}

#[test]
fn a_web_page_keeps_its_links_headings_and_code() {
    let page = "<html><body><!--StartFragment--><h2>Opening <b>hours</b></h2><p>Call <a href=\"https://example.org/a_(b)\">the <i>office</i></a>, or write to <a href=\"mailto:desk@example.org\">desk@example.org</a>.</p><ol start=\"3\"><li>Knock</li><li>Wait</li></ol><blockquote><p>One</p><p>Two</p></blockquote><pre>a  b\n c</pre><p>Run <code>ls *</code></p><img src=\"https://example.org/x.png\" alt=\"The door\"><img src=\"https://example.org/p.gif\" width=1 height=1 alt=\"t\"><!--EndFragment--></body></html>";
    assert_eq!(
        pasted(page).unwrap(),
        "## Opening hours\n\nCall [the *office*](<https://example.org/a_(b)>), or write to <desk@example.org>.\n\n3. Knock\n4. Wait\n\n> One\n>\n> Two\n\n```\na  b\n c\n```\n\nRun `ls *`\n\n[The door](https://example.org/x.png)"
    );
}

/// An "!" just before a link never makes a picture of it: the sign and the link both stay.
#[test]
fn a_sign_before_a_link_makes_no_picture() {
    let written = pasted("<p>Write to me!<a href=\"mailto:jo@example.org\">here</a> or <b>now</b>! <a href=\"https://example.org/\">there</a></p>").unwrap();
    assert_eq!(written, "Write to me\\![here](mailto:jo@example.org) or **now**! [there](https://example.org/)");
    let html = crate::compose::markdown_html(&written);
    assert!(html.contains("mailto:jo@example.org") && html.contains("me!") && !html.contains("<img"), "{html}");
}

#[test]
fn what_says_no_more_than_its_words_is_pasted_plain() {
    assert_eq!(pasted("<meta charset=utf-8><span style=\"color:#123;font-family:Arial\">Only words</span>"), None);
    // An editor of code colours its lines: nothing Markdown says.
    assert_eq!(pasted("<div style=\"font-family:monospace;white-space:pre\"><div><span style=\"color:#00f\">let</span> a = b;</div><div>return a;</div></div>"), None);
    assert_eq!(pasted(&format!("<b>{}</b>", "a".repeat(LONGEST))), None);
    let rows = "<tr><td>1</td><td>2</td></tr>".repeat(1500);
    assert_eq!(pasted(&format!("<table>{rows}</table>")), None);
}

#[test]
fn nothing_active_or_hidden_is_pasted() {
    let html = "<p><b>Read</b> this<script>alert(1)</script><span style=\"display:none\">secret</span> <a href=\"javascript:alert(1)\">here</a></p>";
    assert_eq!(pasted(html).unwrap(), "**Read** this here");
}

/// Signs that Markdown would read are words in the text pasted, and still are when it is read back.
#[test]
fn signs_stay_signs() {
    for words in ["2 * 3 * 4", "snake_case_name", "*stars*", "# not a heading", "1. not a list", "- nor this", "a <b> tag", "[x](y)", "~~kept~~", "`tick`", "C:\\folder\\*", "AT&amp;T", "> said", "_so_"] {
        let escaped_words = words.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let markdown = of_message(&format!("<p>{escaped_words}</p>"));
        let html = crate::compose::markdown_html(&markdown);
        assert_eq!(html.trim(), format!("<p>{}</p>", escaped_words.replace("&gt;", "&gt;")), "{words} → {markdown}");
    }
}

/// What Sioul sends, read back as Markdown, says the same.
#[test]
fn a_round_trip_says_the_same() {
    let text = "# Title\n\nSome **bold**, *italic* and ~~gone~~ words with a [link](https://example.org).\n\n- One\n  - Two\n- Three\n\n1. First\n2. Second\n\n> Quoted\n> **here**\n\n| A | B |\n|---|---:|\n| 1 | 2 |\n\n```\ncode *here*\n```";
    let back = of_message(&crate::compose::markdown_html(text));
    assert_eq!(crate::compose::markdown_html(&back), crate::compose::markdown_html(text), "{back}");
}

/// A page nested without end grows no more than its words, in little time.
#[test]
fn a_crafted_page_stays_small() {
    for (open, close) in [("<blockquote>", "</blockquote>"), ("<ul><li>", "</li></ul>"), ("<ul>", "</ul>"), ("<table><tr><td>", "</td></tr></table>"), ("<b>", "</b>")] {
        let html = format!("{}{}{}", open.repeat(400), "<p>word</p>".repeat(20_000), close.repeat(400));
        let began = std::time::Instant::now();
        let text = of_message(&html);
        assert_eq!(text.matches("word").count(), 20_000, "{open}");
        assert!(text.len() < 20_000 * 60, "{open}: {}", text.len());
        assert!(began.elapsed().as_secs() < 20, "{open}: {:?}", began.elapsed());
    }
}

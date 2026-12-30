// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

use super::super::{Embedding, Pictures, answered_html, read_to_forward};
use super::*;

fn reply(html: &str) -> String {
    quoted_html(html, &mut Pictures::none())
}

fn forward(html: &str, carried: &[(&str, Vec<u8>)]) -> (String, usize) {
    let mut pictures = Pictures { shown: true, carried: carried.iter().map(|(id, bytes)| (id.to_string(), bytes.clone())).collect(), ..Pictures::default() };
    pictures.embedding = Some(Embedding { stamp: "t".into(), faithful: true, ..Embedding::default() });
    let html = quoted_html(html, &mut pictures);
    (html, pictures.embedding.unwrap().parts.len())
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    png.extend(width.to_be_bytes());
    png.extend(height.to_be_bytes());
    png.extend([8, 6, 0, 0, 0]);
    png
}

/// Tables, headings, colours, sizes and spacing leave as they came.
#[test]
fn the_original_keeps_its_look() {
    let html = "<h2 style=\"color:#1a2b3c\">Offer</h2><table width=\"600\" cellpadding=\"4\" cellspacing=\"0\" border=\"1\" bgcolor=\"#ffffff\" style=\"border-collapse:collapse\"><tr><td colspan=\"2\" valign=\"top\" style=\"padding: 4px 8px; background: #eee; color: rgb(10, 20, 30) !important\">Rent</td></tr></table><p align=\"center\"><font color=\"red\" size=\"+1\">Red</font> <s>old</s></p>";
    let out = reply(html);
    for kept in ["<h2 style=\"color:#1a2b3c\">Offer</h2>", "width=\"600\"", "cellpadding=\"4\"", "border=\"1\"", "bgcolor=\"#ffffff\"", "border-collapse:collapse", "colspan=\"2\"", "valign=\"top\"", "padding:4px 8px", "background-color:#eee", "color:rgb(10, 20, 30)", "<p align=\"center\">", "color=\"red\"", "<s>old</s>"] {
        assert!(out.contains(kept), "{kept}: {out}");
    }
    assert!(!out.contains("important") && !out.contains("class=\"gap\"") && !out.contains("-qt-"), "{out}");
    // The page's own colours, around it.
    let page = reply("<html><head><title>x</title></head><body class=\"a\" style=\"background:#111;color:#fff\"><p>Night</p></body></html>");
    assert!(page.starts_with("<div style=\"background-color:#111;color:#fff\">") && page.contains("<p>Night</p>") && !page.contains('x'), "{page}");
}

/// What runs, fetches, lies over the rest or leads into this computer is gone.
#[test]
fn nothing_hostile_is_passed_on() {
    let hostile = [
        "<script>alert(1)</script><p onclick=\"evil()\">a</p>",
        "<a href=\"javascript:evil()\">a</a><a href=\"/etc/passwd\">b</a><a href=\"file:///etc/passwd\">c</a><a href=\"//host/share\">d</a>",
        "<style>@import url(https://evil.example/a.css);p{color:red}</style><p>a</p>",
        "<p style=\"background:url(https://evil.example/a.png);color:red\">a</p>",
        "<p style=\"background-image:url('https://evil.example/a.png')\">a</p>",
        "<p style=\"width:expression(alert(1))\">a</p>",
        "<p style=\"color:re\\64;font-family:'a\\\\'\">a</p>",
        "<p style=\"width:/**/calc(1px);color:var(--x)\">a</p>",
        "<div style=\"position:fixed;top:0;left:0;width:100%;height:100%;z-index:9\">a</div>",
        "<div style=\"margin-top:-500px;float:left;transform:scale(9)\">a</div>",
        "<base href=\"https://evil.example/\"><meta http-equiv=\"refresh\" content=\"0;url=https://evil.example/\"><p>a</p>",
        "<svg><image href=\"https://evil.example/a.svg\"/><script>x</script></svg><p>a</p>",
        "<math><mtext><img src=\"https://evil.example/a.png\"></mtext></math><p>a</p>",
        "<form action=\"https://evil.example/\"><input name=\"x\"><button>a</button></form>",
        "<iframe src=\"https://evil.example/\"></iframe><object data=\"https://evil.example/\"></object><embed src=\"https://evil.example/\"><p>a</p>",
        "<table background=\"https://evil.example/a.png\"><tr><td background=\"https://evil.example/a.png\">a</td></tr></table>",
        "<img src=\"https://evil.example/a.png\" srcset=\"https://evil.example/b.png 2x\" onerror=\"evil()\" alt=\"a\">",
        "<!--[if mso]><img src=\"https://evil.example/a.png\"><![endif]--><p>a</p>",
        "<p style='font-family:\"a\";border:1px solid red;border-image:url(x)'>a</p>",
    ];
    for html in hostile {
        for out in [reply(html), forward(html, &[]).0] {
            let lower = out.to_ascii_lowercase();
            for never in ["script", "<style", "onclick", "onerror", "javascript", "file:", "etc/passwd", "//host", "url(", "expression", "@import", "position", "z-index", "float", "transform", "-500", "<base", "<meta", "<svg", "<math", "<form", "<input", "<iframe", "<object", "<embed", "background=", "srcset", "<!--", "calc", "var(", "\\", "border-image", "<img"] {
                assert!(!lower.contains(never), "{never} of {html}: {out}");
            }
            assert!(out.contains('a'), "its words stay: {out}");
        }
    }
}

/// What was hidden goes with what it holds; a size of nothing that the
/// elements inside undo, as page layouts write it, hides only its own words.
#[test]
fn what_nobody_saw_is_not_passed_on() {
    for hidden in [
        "<div style=\"display:none !important\">secret<table><tr><td>secret</td></tr></table></div>",
        "<span style=\"visibility: hidden\">secret</span>",
        "<div style=\"max-height:0;overflow:hidden\">secret</div>",
        "<div style=\"opacity:0\">secret<br>secret</div>",
        "<p style=\"font-size:0px\">secret</p>",
        "<p style=\"font-size:1px;color:#fff\">secret</p>",
        "<p hidden>secret</p>",
    ] {
        let out = reply(&format!("<p>Before</p>{hidden}<p>After</p>"));
        assert!(!out.contains("secret") && out.contains("Before") && out.contains("After"), "{hidden}: {out}");
    }
    let layout = reply("<table><tr><td style=\"font-size:0px;padding:10px\">gap<div style=\"font-size:13px\">Words</div></td></tr></table>");
    assert!(layout.contains("Words") && !layout.contains("gap"), "{layout}");
    let open = reply("<div style=\"max-height:0\">Seen</div>");
    assert!(open.contains("Seen"), "nothing clips it: {open}");
}

/// Its own pictures go with a forward, in their place; one of the network is
/// a link there, its words in a reply; a tracking one is nothing anywhere.
#[test]
fn pictures_go_where_they_belong() {
    let html = "<p>Logo <img src=\"cid:Logo@x\" alt=\"Our logo\" width=\"40\" style=\"border:0\"> <img src=\"https://shop.example/a/b.png\" alt=\"A chair\"> <img src=\"https://shop.example/open.gif\" width=\"1\" height=\"1\"></p><a href=\"https://shop.example/buy\"><img src=\"https://shop.example/button.png\"></a><img src=\"https://shop.example/line.png\" alt=\"\">";
    let (out, embedded) = forward(html, &[("logo@x", png(80, 40))]);
    assert_eq!(embedded, 1);
    assert!(out.contains("<img src=\"cid:t.1@forwarded\" width=\"40\" alt=\"Our logo\" style=\"border:0\">"), "{out}");
    assert!(out.contains("<a href=\"https://shop.example/a/b.png\">A chair</a>"), "{out}");
    assert!(out.contains("<a href=\"https://shop.example/buy\">shop.example/…</a>"), "a link that was a picture is not lost: {out}");
    assert!(!out.contains("open.gif") && !out.contains("line.png") && out.matches("<img").count() == 1, "{out}");
    let answer = reply(html);
    assert!(!answer.contains("<img") && answer.contains("A chair") && !answer.contains("b.png") && !answer.contains("Our logo"), "{answer}");
}

/// Hostile sizes read in linear time, as the reader's.
#[test]
fn hostile_html_is_quoted_in_linear_time() {
    let bound = std::time::Duration::from_secs(if cfg!(debug_assertions) { 20 } else { 2 });
    let deep = "<div>".repeat(10_000);
    let hidden = "<div style=\"display:none\">".repeat(10_000);
    let style = format!("<p style=\"{}\">a</p>", "color:red;".repeat(100_000));
    let quotes = format!("<p style=\"{}\">a</p>", "'(".repeat(200_000));
    let links = "<a href=\"https://a.example/\"><img src=\"https://a.example/b\">".repeat(20_000);
    for (what, html) in [("deep", deep), ("hidden", hidden), ("a long style", style), ("quotes", quotes), ("links", links)] {
        let start = std::time::Instant::now();
        let _ = (reply(&html), forward(&html, &[]));
        assert!(start.elapsed() < bound, "{what}: {:?}", start.elapsed());
    }
}

/// The messages an original quotes itself can be left out, its own words not.
#[test]
fn a_long_reply_leaves_the_older_messages_out() {
    let html = "<p>Latest</p><div class=\"gmail_quote\"><blockquote>Older</blockquote></div>";
    assert!(answered_html(html, true).contains("Older"));
    let short = answered_html(html, false);
    assert!(short.contains("Latest") && !short.contains("Older"), "{short}");
}

/// A forward reads as the reader simplifies it when the message was held for usurped.
#[test]
fn a_usurped_message_is_forwarded_without_its_look() {
    let raw = b"From: a@example.org\r\nTo: b@example.net\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<table bgcolor=\"#003366\"><tr><td style=\"color:#fff\">Your bank</td></tr></table>\r\n";
    let look = |plain| read_to_forward(raw, plain).unwrap().0.html.unwrap().main;
    assert!(look(false).contains("bgcolor") && look(false).contains("<table"));
    assert!(!look(true).contains("bgcolor") && !look(true).contains("<table") && look(true).contains("Your bank"));
}

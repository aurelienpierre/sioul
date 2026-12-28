// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The programs' sources as the guards that scan them read them: the
//! agenda's (every writer of an event through the one rule, no server
//! resource without a typed name) and the network's doors
//! (`network_doors_tests`). For this crate's tests alone.

/// Each line of a source outside its tests (each `#[cfg(test)]` item
/// left out wherever it stands, the rest read on): the function it is
/// in (by its first line, and its name) and its code (a function's
/// first line by what follows its `{`: a one-line function's body).
pub(crate) fn lines_of(text: &str) -> Vec<(usize, String, String)> {
    let (mut out, mut start, mut function) = (Vec::new(), 0usize, String::new());
    let all: Vec<&str> = text.lines().collect();
    let mut n = 0;
    while n < all.len() {
        let code = all[n].trim_start();
        if code.starts_with("#[cfg(test)]") {
            // The item it marks, past its other attributes: to the line closing it at its indent.
            let mut item = n + 1;
            while all.get(item).is_some_and(|l| l.trim_start().starts_with("#[")) {
                item += 1;
            }
            let Some(head) = all.get(item) else { break };
            let closing = format!("{}}}", &head[..head.len() - head.trim_start().len()]);
            n = if head.trim_end().ends_with('{') { all.iter().skip(item + 1).position(|l| l.trim_end() == closing).map_or(all.len(), |p| item + 2 + p) } else { item + 1 };
            continue;
        }
        let head = ["pub(crate) ", "pub(super) ", "pub ", "const ", "async ", "unsafe ", "extern \"C\" "].iter().fold(code, |c, p| c.strip_prefix(p).unwrap_or(c));
        let mut text = code;
        if let Some(name) = head.strip_prefix("fn ") {
            function = name.split(['(', '<']).next().unwrap_or("").to_string();
            start = n;
            text = code.split_once('{').map_or("", |(_, body)| body);
        }
        if !code.starts_with("//") {
            out.push((start, function.clone(), text.to_string()));
        }
        n += 1;
    }
    out
}

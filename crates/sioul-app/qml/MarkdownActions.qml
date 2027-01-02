// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What each formatting action does to a Markdown text: bold, italics, strike-through, the three
// lists, the link, the headings, and Enter in a list. Each is asked on the exact text and the
// selection, and answers one replacement with the selection that follows:
//
//     change("bold", text, start, end)  →  { from, to, insert, start, end }, or null: nothing to do
//
// Only what the action changes is replaced: no other character moves, and it is one step of Undo
// (MarkdownField.qml applies it). The marks are the ones every Markdown reader knows (`**`, `*`,
// `~~`, `- `, `1. `, `- [ ] `, `# `, `[words](address)`), never HTML. Asked again on its own
// result, an action takes its marks off. Without a selection, it is done to the word or the line
// the cursor is in. Positions count UTF-16 units, as Qt and JavaScript both do.

import QtQml

QtObject {
    id: actions

    // Every action, in the bar's order (MarkdownBar.qml); its words are `text-format-<id>`.
    readonly property var all: ["bold", "italic", "list", "tick", "link", "numbers", "strike", "heading1", "heading2", "heading3"]
    readonly property var marks: ({ bold: "**", italic: "*", strike: "~~" })
    // An address alone: the link is made around it, its words to type.
    readonly property var address: /^(?:https?:\/\/|mailto:|tel:)\S+$/i

    function change(id, text, start, end) {
        const from = Math.max(0, Math.min(start, end, text.length))
        const to = Math.min(text.length, Math.max(start, end, 0))
        if (actions.marks[id] !== undefined)
            return actions.inline(id, text, from, to)
        if (id === "link")
            return actions.link(text, from, to)
        return actions.lines(id, text, from, to)
    }

    // ---- Edits put together

    // `edits`, each { at, cut, put, before }: `cut` characters at `at` replaced by `put`; a cursor
    // standing at `at` stays before what is put with `before`, else goes after it. Made one
    // replacement, from the first to the last. null when nothing would change.
    function joined(text, edits, start, end) {
        const order = edits.map((edit, i) => ({ edit: edit, i: i })).sort((a, b) => a.edit.at - b.edit.at || a.i - b.i).map(one => one.edit)
        if (order.length === 0)
            return null
        const from = order[0].at
        let to = from
        let put = ""
        let first = start
        let last = end
        for (const edit of order) {
            put += text.slice(to, edit.at) + edit.put
            to = Math.max(to, edit.at + edit.cut)
            const grown = edit.put.length - edit.cut
            const moved = place => place > edit.at + edit.cut || (place === edit.at + edit.cut && edit.cut > 0) ? grown
                : place > edit.at ? edit.at - place + edit.put.length
                : place === edit.at && !edit.before && edit.cut === 0 ? edit.put.length : 0
            first += moved(start)
            last += moved(end)
        }
        if (put === text.slice(from, to))
            return null
        return { from: from, to: to, insert: put, start: Math.min(first, last), end: Math.max(first, last) }
    }

    // ---- Lines

    function lineStart(text, at) {
        return at <= 0 ? 0 : text.lastIndexOf("\n", at - 1) + 1
    }
    function lineEnd(text, at) {
        const end = text.indexOf("\n", at)
        return end < 0 ? text.length : end
    }

    // A line's parts: what quotes it, its indentation, its heading's or item's marks, its box, its words.
    function parts(line) {
        const read = /^((?: {0,3}> ?)*)([ \t]*)(?:(#{1,6})(?:[ \t]+|$)|([-*+]|\d{1,9}[.)])(?:([ \t]+)(?:(\[[ xX-]\])(?:[ \t]+|$))?|$))?/.exec(line)
        const marker = read[4] || ""
        return {
            quote: read[1],
            indent: read[2],
            level: read[3] ? read[3].length : 0,
            bullet: marker,
            // The item's words begin this far after its indentation: what is under it is indented as much.
            reach: marker === "" ? 0 : marker.length + (read[5] || " ").length,
            box: read[6] || "",
            words: read[0].length,
            marks: read[0].length - read[1].length - read[2].length
        }
    }
    function isNumber(bullet) {
        return /^\d/.test(bullet)
    }
    // A line that begins a block of its own, whatever is above it.
    function beginsBlock(line) {
        const read = actions.parts(line)
        return read.level > 0 || read.bullet !== "" || read.quote !== "" || /^\s*(?:```|~~~)/.test(line)
    }
    // Inside a fenced block, where nothing is Markdown.
    function fenced(text, at) {
        const fences = text.slice(0, actions.lineStart(text, at)).match(/^[ \t]*(?:```|~~~)/gm)
        return fences !== null && fences.length % 2 === 1
    }

    // ---- Bold, italics, strike-through

    function isSpace(c) {
        return c === undefined || c === "" || /\s/.test(c)
    }
    function isSign(c) {
        return c !== undefined && /[!-\/:-@\[-`{-~\u00a1-\u00a9\u00ab-\u00b1\u00b4\u00b6-\u00b8\u00bb\u00bf\u00d7\u00f7\u2010-\u2027\u2030-\u205e\u20a0-\u20cf]/.test(c)
    }
    function isWord(c) {
        return c !== undefined && c !== "" && !actions.isSpace(c) && (!actions.isSign(c) || c === "\u2019" || c === "'" || c === "-")
    }

    // The paragraph around `at`: emphasis may go over its lines, never out of it.
    function paragraph(text, at) {
        let from = actions.lineStart(text, at)
        while (from > 0 && !actions.beginsBlock(text.slice(from, actions.lineEnd(text, from)))) {
            const above = actions.lineStart(text, from - 1)
            const line = text.slice(above, from - 1)
            if (line.trim() === "" || actions.parts(line).level > 0)
                break
            from = above
        }
        let to = actions.lineEnd(text, at)
        while (to < text.length && actions.parts(text.slice(from, to)).level === 0) {
            const below = text.slice(to + 1, actions.lineEnd(text, to + 1))
            if (below.trim() === "" || actions.beginsBlock(below))
                break
            to += 1 + below.length
        }
        return { from: from, to: to }
    }

    // What is emphasised between `from` and `to`, as CommonMark reads it: each { kind, open, close,
    // size }, its marks' places and their length. Code and links' addresses hold none.
    function spans(text, from, to) {
        const found = []
        const waiting = []
        let i = from + actions.parts(text.slice(from, actions.lineEnd(text, from))).words
        while (i < to) {
            const c = text[i]
            if (c === "\\") {
                i += 2
                continue
            }
            if (c === "`") {
                let size = 1
                while (text[i + size] === "`")
                    size += 1
                let close = i + size
                while (close < to) {
                    if (text[close] !== "`") {
                        close += 1
                        continue
                    }
                    let run = 1
                    while (text[close + run] === "`")
                        run += 1
                    if (run === size)
                        break
                    close += run
                }
                i = close < to ? close + size : i + size
                continue
            }
            if (c === "]" && text[i + 1] === "(") {
                const shut = /^\]\((?:\\.|[^()\\\n]|\([^()\n]*\))*\)/.exec(text.slice(i, Math.min(to, i + 4000)))
                i += shut ? shut[0].length : 1
                continue
            }
            if (c !== "*" && c !== "_" && c !== "~") {
                i += 1
                continue
            }
            let size = 1
            while (i + size < to && text[i + size] === c)
                size += 1
            const before = i > from ? text[i - 1] : ""
            const after = i + size < to ? text[i + size] : ""
            const opens = !actions.isSpace(after) && (!actions.isSign(after) || actions.isSpace(before) || actions.isSign(before))
            const closes = !actions.isSpace(before) && (!actions.isSign(before) || actions.isSpace(after) || actions.isSign(after))
            const canOpen = opens && (c !== "_" || !closes || actions.isSign(before))
            const canClose = closes && (c !== "_" || !opens || actions.isSign(after))
            let left = size
            let at = i
            while (canClose && left > 0) {
                let k = waiting.length - 1
                while (k >= 0 && !(waiting[k].c === c && (c === "~" ? waiting[k].left === left && left <= 2
                        : !((waiting[k].both || (canOpen && canClose)) && (waiting[k].size + size) % 3 === 0 && !(waiting[k].size % 3 === 0 && size % 3 === 0)))))
                    k -= 1
                if (k < 0)
                    break
                const opener = waiting[k]
                const used = c === "~" ? left : opener.left >= 2 && left >= 2 ? 2 : 1
                opener.left -= used
                found.push({ kind: c === "~" ? "strike" : used === 2 ? "bold" : "italic", open: opener.at + opener.left, close: at, size: used })
                at += used
                left -= used
                waiting.length = opener.left > 0 ? k + 1 : k
            }
            if (canOpen && left > 0)
                waiting.push({ c: c, at: at, left: left, size: size, both: canOpen && canClose })
            i += size
        }
        return found
    }

    function runBefore(text, at, c) {
        let n = 0
        while (at - n > 0 && text[at - n - 1] === c)
            n += 1
        return n
    }
    function runAfter(text, at, c) {
        let n = 0
        while (text[at + n] === c)
            n += 1
        return n
    }

    function inline(id, text, start, end) {
        const mark = actions.marks[id]
        let from = start
        let to = end
        while (from < to && actions.isSpace(text[from]))
            from += 1
        while (to > from && actions.isSpace(text[to - 1]))
            to -= 1
        if (from === to) {
            from = to = end
            const around = actions.paragraph(text, from)
            const inside = actions.spans(text, around.from, around.to).filter(s => s.kind === id && s.open <= from && from <= s.close + s.size)
            if (inside.length > 0)
                return actions.joined(text, actions.unmarked(inside), start, end)
            while (from > 0 && actions.isWord(text[from - 1]))
                from -= 1
            while (actions.isWord(text[to]))
                to += 1
            if (from === to) {
                // Nothing there: the marks, the cursor between them; or the empty marks it stands in, taken off.
                const both = Math.min(actions.runBefore(text, from, mark[0]), actions.runAfter(text, from, mark[0]))
                if (id === "italic" ? both % 2 === 1 : both >= 2)
                    return actions.joined(text, [{ at: from - mark.length, cut: 2 * mark.length, put: "" }], from, from)
                return actions.joined(text, [{ at: from, cut: 0, put: mark }, { at: from, cut: 0, put: mark, before: true }], from, from)
            }
        }
        // Each line's words apart, without the marks that begin the line.
        const pieces = []
        for (let at = actions.lineStart(text, from); at <= to;) {
            const shut = actions.lineEnd(text, at)
            let a = Math.max(from, at + actions.parts(text.slice(at, shut)).words)
            let b = Math.min(to, shut)
            while (a < b && actions.isSpace(text[a]))
                a += 1
            while (b > a && actions.isSpace(text[b - 1]))
                b -= 1
            if (a < b) {
                const around = actions.paragraph(text, a)
                const near = actions.spans(text, around.from, around.to).filter(s => s.kind === id && s.open < b && s.close + s.size > a)
                const inside = near.filter(s => s.open <= a && b <= s.close + s.size)
                // Marks right around it which no reader takes for marks (« **l’**eau »): taken off all the same.
                const first = a + actions.runAfter(text, a, mark[0])
                const last = b - actions.runBefore(text, b, mark[0])
                const both = first < last ? Math.min(actions.runBefore(text, first, mark[0]), actions.runAfter(text, last, mark[0])) : 0
                if (near.length === 0 && (id === "italic" ? both % 2 === 1 : both >= 2))
                    inside.push({ open: first - mark.length, close: last, size: mark.length })
                pieces.push({ a: a, b: b, near: near, inside: inside })
            }
            at = shut + 1
        }
        if (pieces.length === 0)
            return null
        if (pieces.every(piece => piece.inside.length > 0)) {
            const off = []
            for (const piece of pieces)
                for (const span of piece.inside)
                    if (!off.some(one => one.open === span.open))
                        off.push(span)
            return actions.joined(text, actions.unmarked(off), start, end)
        }
        const edits = []
        let done = -1
        for (const piece of pieces) {
            if (piece.inside.length > 0 || piece.a < done)
                continue
            // What it crosses is taken in: one pair of marks around it all.
            const a = piece.near.reduce((least, s) => Math.min(least, s.open), piece.a)
            const b = piece.near.reduce((most, s) => Math.max(most, s.close + s.size), piece.b)
            edits.push({ at: a, cut: 0, put: mark })
            for (const edit of actions.unmarked(piece.near))
                edits.push(edit)
            edits.push({ at: b, cut: 0, put: mark, before: true })
            done = b
        }
        return actions.joined(text, edits, start, end)
    }

    function unmarked(list) {
        const edits = []
        for (const span of list) {
            edits.push({ at: span.open, cut: span.size, put: "" })
            edits.push({ at: span.close, cut: span.size, put: "" })
        }
        return edits
    }

    // ---- The link

    function link(text, start, end) {
        const first = actions.lineStart(text, start)
        const shut = actions.lineEnd(text, start)
        const line = text.slice(first, shut)
        let from = Math.max(start, first + Math.min(actions.parts(line).words, line.length))
        let to = Math.max(from, Math.min(end, shut))
        const links = /(^|[^!\\])\[((?:\\.|[^\[\]\\])*)\]\(((?:\\.|[^()\\]|\([^()]*\))*)\)/g
        for (let read = links.exec(line); read !== null; read = links.exec(line)) {
            const open = first + read.index + read[1].length
            const close = first + read.index + read[0].length
            // The next one may begin right after this one.
            links.lastIndex -= 1
            if (from === to ? open <= from && from <= close : open < to && close > from) {
                const words = read[2] !== "" ? read[2] : read[3]
                return { from: open, to: close, insert: words, start: open, end: open + words.length }
            }
        }
        while (from < to && actions.isSpace(text[from]))
            from += 1
        while (to > from && actions.isSpace(text[to - 1]))
            to -= 1
        if (from === to) {
            from = to = Math.max(Math.min(end, shut), from)
            while (from > first && !actions.isSpace(text[from - 1]))
                from -= 1
            while (to < shut && !actions.isSpace(text[to]))
                to += 1
            // The word, but for an address, which holds signs.
            if (!actions.address.test(text.slice(from, to))) {
                from = to = Math.max(Math.min(end, shut), first + Math.min(actions.parts(line).words, line.length))
                while (from > first && actions.isWord(text[from - 1]))
                    from -= 1
                while (to < shut && actions.isWord(text[to]))
                    to += 1
            }
        }
        const words = text.slice(from, to)
        if (actions.address.test(words)) {
            const held = actions.balanced(words) ? words : "<" + words + ">"
            return { from: from, to: to, insert: "[](" + held + ")", start: from + 1, end: from + 1 }
        }
        const at = words === "" ? from + 1 : from + words.length + 3
        return { from: from, to: to, insert: "[" + words + "]()", start: at, end: at }
    }
    function balanced(words) {
        let depth = 0
        for (const c of words) {
            depth += c === "(" ? 1 : c === ")" ? -1 : 0
            if (depth < 0)
                return false
        }
        return depth === 0
    }

    // ---- Lists and headings

    // The number that follows the items above `at`, at the same indentation; 1 without any.
    function numberAfter(text, at, indent) {
        let end = at - 1
        while (end >= 0) {
            const from = actions.lineStart(text, end)
            const line = text.slice(from, end)
            const read = actions.parts(line)
            if (line.trim() === "" || read.indent.length < indent)
                return 1
            if (read.indent.length === indent)
                return actions.isNumber(read.bullet) ? parseInt(read.bullet) + 1 : 1
            end = from - 1
        }
        return 1
    }

    function lines(id, text, start, end) {
        // A selection that ends at the start of a line does not hold that line.
        const last = end > start && text[end - 1] === "\n" ? end - 1 : end
        const rows = []
        for (let at = actions.lineStart(text, start); at <= last;) {
            const shut = actions.lineEnd(text, at)
            const line = text.slice(at, shut)
            rows.push({ at: at, line: line, read: actions.parts(line), blank: line.trim() === "" })
            at = shut + 1
        }
        const done = rows.length === 1 ? rows : rows.filter(row => !row.blank)
        if (done.length === 0)
            return null
        const level = id.startsWith("heading") ? parseInt(id.slice(7)) : 0
        const has = read => level > 0 ? read.level === level
            : id === "tick" ? read.box !== ""
            : read.bullet !== "" && read.box === "" && actions.isNumber(read.bullet) === (id === "numbers")
        const off = done.every(row => has(row.read))
        const edits = []
        // What is under an item stays under it: moved as its words are, past the selection too.
        const held = []
        const shiftOf = read => {
            while (held.length > 0 && read.indent.length < held[held.length - 1].reach)
                held.pop()
            return held.length > 0 ? held[held.length - 1].shift : 0
        }
        const shifted = (at, read, shift) => {
            if (shift === 0 || read.indent.indexOf("\t") >= 0)
                return
            const begin = at + read.quote.length
            if (shift > 0)
                edits.push({ at: begin, cut: 0, put: " ".repeat(shift) })
            else
                edits.push({ at: begin, cut: Math.min(-shift, read.indent.length), put: "" })
        }
        const counts = {}
        for (const row of rows) {
            if (row.blank && done.length !== 1)
                continue
            const read = row.read
            const depth = read.indent.length
            const shift = shiftOf(read)
            let marker = ""
            if (!off) {
                if (level > 0) {
                    marker = "#".repeat(level) + " "
                } else if (id === "list") {
                    marker = (read.bullet !== "" && !actions.isNumber(read.bullet) ? read.bullet : "-") + " "
                } else if (id === "tick") {
                    marker = (read.bullet || "-") + " " + (read.box || "[ ]") + " "
                } else {
                    for (const deeper of Object.keys(counts))
                        if (Number(deeper) > depth)
                            delete counts[deeper]
                    counts[depth] = counts[depth] === undefined ? actions.numberAfter(text, row.at, depth) : counts[depth] + 1
                    marker = counts[depth] + ". "
                }
            }
            shifted(row.at, read, shift)
            const reach = level > 0 || off || marker === "" ? 0 : id === "tick" ? marker.length - (read.box || "[ ]").length - 1 : marker.length
            const begin = row.at + read.quote.length + depth
            const apart = !off && level === 0 && read.bullet === ""
            const gap = apart && row === done[0] && actions.plainAbove(text, row.at) ? "\n" : ""
            if (gap !== "")
                edits.push({ at: row.at, cut: 0, put: gap })
            if (has(read) && !off) {
                // Already so: left as it is.
            } else {
                edits.push({ at: begin, cut: read.marks, put: marker })
            }
            if (apart && row === done[done.length - 1] && actions.plainBelow(text, row.at + row.line.length))
                edits.push({ at: row.at + row.line.length, cut: 0, put: "\n", before: true })
            if (read.bullet !== "")
                held.push({ reach: depth + read.reach, shift: shift + (has(read) && !off ? 0 : reach - read.reach) })
        }
        let at = rows[rows.length - 1].at + rows[rows.length - 1].line.length + 1
        while (held.length > 0 && at <= text.length) {
            const shut = actions.lineEnd(text, at)
            const line = text.slice(at, shut)
            if (line.trim() !== "") {
                const read = actions.parts(line)
                const shift = shiftOf(read)
                if (held.length === 0)
                    break
                shifted(at, read, shift)
            }
            at = shut + 1
        }
        return actions.joined(text, edits, start, end)
    }

    // Words right above or below, which a list beside them would take in, or not be read under.
    function plainAbove(text, at) {
        if (at === 0)
            return false
        const line = text.slice(actions.lineStart(text, at - 1), at - 1)
        return line.trim() !== "" && !actions.beginsBlock(line) && !/^[ \t]/.test(line)
    }
    function plainBelow(text, at) {
        if (at >= text.length)
            return false
        const line = text.slice(at + 1, actions.lineEnd(text, at + 1))
        return line.trim() !== "" && !actions.beginsBlock(line) && !/^[ \t]/.test(line)
    }

    // ---- Enter in a list

    // Enter on an item: the next item, its box to tick, its number the next one; on an item without
    // words, the list ends, or goes one level out. null anywhere else: a plain new line.
    function enter(text, at) {
        const from = actions.lineStart(text, at)
        const shut = actions.lineEnd(text, at)
        const read = actions.parts(text.slice(from, shut))
        if (read.bullet === "" || at < from + read.words || actions.fenced(text, at))
            return null
        const begin = from + read.quote.length
        if (text.slice(from + read.words, shut).trim() === "") {
            const outer = actions.itemAround(text, from, read.indent.length)
            if (outer === null)
                return { from: begin, to: shut, insert: "", start: begin, end: begin }
            const marker = actions.nextMarker(outer)
            const put = outer.indent + marker
            return { from: begin, to: shut, insert: put, start: begin + put.length, end: begin + put.length }
        }
        let to = at
        while (to < shut && (text[to] === " " || text[to] === "\t"))
            to += 1
        const put = "\n" + read.quote + read.indent + actions.nextMarker(read)
        return { from: at, to: to, insert: put, start: at + put.length, end: at + put.length }
    }
    function nextMarker(read) {
        const number = actions.isNumber(read.bullet)
        return (number ? (parseInt(read.bullet) + 1) + read.bullet.slice(-1) : read.bullet) + " " + (read.box !== "" ? "[ ] " : "")
    }
    // The item that holds the one at `from`, indented by `indent`; null for an item of the first level.
    function itemAround(text, from, indent) {
        let end = from - 1
        while (indent > 0 && end >= 0) {
            const start = actions.lineStart(text, end)
            const line = text.slice(start, end)
            const read = actions.parts(line)
            if (read.bullet !== "" && read.indent.length < indent)
                return read
            if (line.trim() !== "" && read.bullet === "" && read.indent === "")
                return null
            end = start - 1
        }
        return null
    }

    // Shift+Enter on an item: a line more under its words, no new item. null anywhere else.
    function lineUnder(text, start, end) {
        const from = actions.lineStart(text, start)
        const read = actions.parts(text.slice(from, actions.lineEnd(text, start)))
        if (read.bullet === "" || start < from + read.words)
            return null
        const put = "\n" + read.quote + read.indent + " ".repeat(read.reach)
        return { from: start, to: end, insert: put, start: start + put.length, end: start + put.length }
    }
}

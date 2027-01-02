// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What each formatting action makes of a Markdown text (MarkdownActions.qml). The selection is
// written « [ » « ] » as ⟦ ⟧ and the cursor as ¦, so that each case reads as the screen does; asked
// again on its result, an action gives the text back. Over generated texts, nothing outside the
// replacement changes. Run by tools/qml-test.sh.

import QtQuick
import QtTest
import "../../qml"

Item {
    MarkdownActions {
        id: actions
    }

    TestCase {
        name: "MarkdownActions"

        function read(shown) {
            const caret = shown.indexOf("¦")
            if (caret >= 0)
                return { text: shown.replace("¦", ""), start: caret, end: caret }
            return { text: shown.replace(/[⟦⟧]/g, ""), start: shown.indexOf("⟦"), end: shown.indexOf("⟧") - 1 }
        }
        function shown(text, start, end) {
            return start === end ? text.slice(0, start) + "¦" + text.slice(start) : text.slice(0, start) + "⟦" + text.slice(start, end) + "⟧" + text.slice(end)
        }
        function done(before, change) {
            return change === null ? "nothing" : shown(before.text.slice(0, change.from) + change.insert + before.text.slice(change.to), change.start, change.end)
        }
        function act(id, before) {
            const from = read(before)
            return done(from, actions.change(id, from.text, from.start, from.end))
        }

        // Bold, italics or strike-through over any words: all of them have it, or none when it was taken
        // off; the other emphases keep their words.
        function worn(text, kind) {
            const all = actions.spans(text, 0, text.length).filter(s => s.kind === kind)
            return Array.from(text).map((c, i) => /[a-z]/.test(c) ? (all.some(s => s.open < i && i < s.close) ? c.toUpperCase() : c) : "").join("")
        }
        function test_every_word_chosen_wears_it() {
            const ids = ["bold", "italic", "strike"]
            let seed = 7
            const next = n => (seed = (seed * 1103515245 + 12345) % 2147483648) % n
            for (let round = 0; round < 1500; ++round) {
                let text = "ab cd ef gh ij kl"
                const path = []
                for (let step = 0; step < 4; ++step) {
                    const places = []
                    for (let i = 0; i < text.length; ++i)
                        if (/[a-z]/.test(text[i]))
                            places.push(i)
                    const one = next(places.length)
                    const two = next(places.length)
                    // Whole words, as a person chooses them.
                    const first = Math.min(one, two) & ~1
                    const last = Math.max(one, two) | 1
                    const id = ids[next(3)]
                    const change = actions.change(id, text, places[first], places[last] + 1)
                    const after = text.slice(0, change.from) + change.insert + text.slice(change.to)
                    path.push(id + " " + first + "-" + last + ": " + after)
                    const now = worn(after, id)
                    const chosen = now.slice(first, last + 1)
                    verify(chosen === chosen.toUpperCase() || chosen === chosen.toLowerCase(), path.join("\n"))
                    for (const other of ids)
                        if (other !== id)
                            compare(worn(after, other), worn(text, other), path.join("\n"))
                    verify(!/[*~]/.test(drawn(after)), "a mark drawn: " + path.join("\n"))
                    text = after
                }
            }
        }
        // The text without the marks a reader takes for marks.
        function drawn(text) {
            const gone = {}
            for (const s of actions.spans(text, 0, text.length))
                for (let i = 0; i < s.size; ++i)
                    gone[s.open + i] = gone[s.close + i] = true
            return Array.from(text).filter((c, i) => !gone[i]).join("")
        }
        // A long text of lines without a blank one between them: no freeze.
        function test_a_long_text_is_quick() {
            const text = Array(1500).fill("Some words of an address list, a line each, no blank").join("\n")
            const begun = Date.now()
            const change = actions.change("bold", text, 0, text.length)
            verify(change !== null)
            verify(Date.now() - begun < 1500, (Date.now() - begun) + " ms")
        }

        function test_actions_data() {
            return [
                // Asked again: back to the text before.
                { id: "bold", before: "Bring the ⟦folder⟧ today", after: "Bring the **⟦folder⟧** today", back: true },
                { id: "bold", before: "Bring the ⟦ folder ⟧today", after: "Bring the ⟦ **folder** ⟧today", back: true },
                { id: "bold", before: "Bring the fol¦der", after: "Bring the **fol¦der**", back: true },
                { id: "bold", before: "a ¦ b", after: "a **¦** b", back: true },
                { id: "italic", before: "a ¦ b", after: "a *¦* b", back: true },
                { id: "strike", before: "¦", after: "~~¦~~", back: true },
                { id: "italic", before: "L’au¦be", after: "*L’au¦be*", back: true },
                { id: "strike", before: "⟦no⟧ yes", after: "~~⟦no⟧~~ yes", back: true },
                { id: "italic", before: "**⟦x⟧**", after: "***⟦x⟧***", back: true },
                { id: "bold", before: "*⟦x⟧*", after: "***⟦x⟧***", back: true },
                // Inside a word, marks beside a sign are read by nobody: the sign stays out.
                { id: "bold", before: "⟦l’⟧eau", after: "**⟦l**’⟧eau", back: true },
                { id: "bold", before: "dire⟦« oui »⟧x", after: "dire⟦« **oui** »⟧x", back: true },
                // Another emphasis crossed is taken whole; nothing of it is lost.
                { id: "bold", before: "a ⟦b ~~c⟧~~ d", after: "a **⟦b ~~c⟧~~** d", back: true },
                { id: "bold", before: "⟦a *b⟧ c*", after: "**⟦a *b⟧ c***" },
                { id: "italic", before: "*a ⟦b c* *d⟧ e*", after: "a ⟦b c d⟧ e" },
                { id: "bold", before: "a ⟦b `c⟧ d` e", after: "a **⟦b `c⟧ d`** e" },
                { id: "bold", before: "see [the ⟦page](http://a.or⟧g) now", after: "see **[the ⟦page](http://a.or⟧g)** now" },
                { id: "bold", before: "[the ⟦page⟧](http://a.org)", after: "[the **⟦page⟧**](http://a.org)", back: true },
                // Nothing in code, in an address, in a note's properties, on a rule.
                { id: "bold", before: "`a b¦c`", after: "nothing" },
                { id: "bold", before: "[x](http://a.or¦g)", after: "nothing" },
                // An address written alone stays whole: nothing in it, the marks around it from its edge.
                { id: "bold", before: "see <https://a.org/pa¦th>", after: "nothing" },
                { id: "bold", before: "see https://a.org/pa¦th.", after: "nothing" },
                { id: "italic", before: "jane.do¦e@example.org", after: "nothing" },
                { id: "italic", before: "(jane.⟦do⟧e@example.org)", after: "nothing" },
                { id: "link", before: "<http://a¦.org>", after: "nothing" },
                { id: "bold", before: "see ⟦https⟧://a.org/b_c.", after: "see **⟦https⟧://a.org/b_c**." },
                { id: "bold", before: "**⟦https://a.org/b⟧**", after: "⟦https://a.org/b⟧" },
                { id: "link", before: "`a b¦c`", after: "nothing" },
                { id: "bold", before: "```\na¦b\n```", after: "nothing" },
                { id: "list", before: "~~~\na¦b", after: "nothing" },
                { id: "list", before: "- - ¦-", after: "nothing" },
                { id: "list", before: "⟦---\ntags: [a]\n---\none⟧", after: "⟦---\ntags: [a]\n---\n- one⟧" },
                { id: "bold", before: "⟦---\ntags: [a]\n---\none⟧", after: "⟦---\ntags: [a]\n---\n**one⟧**", back: true },
                // An item no more, in the middle of a list: a paragraph of its own.
                { id: "tick", before: "- [ ] milk\n- [x] bre¦ad\n- [ ] eggs", after: "- [ ] milk\n\nbre¦ad\n- [ ] eggs" },
                { id: "numbers", before: "1. milk\n2. bre¦ad\n3. eggs", after: "1. milk\n\nbre¦ad\n\n3. eggs" },
                // Each line's words apart, the marks that begin a line outside.
                { id: "bold", before: "⟦- one\n\n- [ ] two⟧", after: "⟦- **one**\n\n- [ ] **two⟧**", back: true },
                { id: "bold", before: "⟦# Title⟧", after: "⟦# **Title⟧**", back: true },
                // The marks inside the selection, or the cursor anywhere in the words they hold.
                { id: "bold", before: "a ⟦**b c**⟧ d", after: "a ⟦b c⟧ d" },
                { id: "bold", before: "a **b c¦c d** e", after: "a b c¦c d e" },
                { id: "bold", before: "a **b ⟦c⟧ d** e", after: "a b ⟦c⟧ d e" },
                { id: "italic", before: "an _old wo¦rd_ here", after: "an old wo¦rd here" },
                { id: "bold", before: "__o¦ld__", after: "o¦ld" },
                // A part emphasised already: one pair around it all.
                { id: "bold", before: "⟦a **b**⟧ c", after: "**⟦a b⟧** c" },
                { id: "bold", before: "a **b ⟦c** d⟧ e", after: "a **b ⟦c d⟧** e" },
                // What is no emphasis stays as it is.
                { id: "italic", before: "snake_ca¦se_name", after: "snake_*ca¦se*_name" },
                { id: "bold", before: "2 * 3 * ¦x", after: "2 * 3 * **¦x**" },
                { id: "bold", before: "`**a**` ¦b", after: "`**a**` **¦b**" },
                { id: "bold", before: "\\*\\*a¦b", after: "\\*\\***a¦b**" },
                { id: "bold", before: "**one\nt¦wo** x", after: "one\nt¦wo x" },

                { id: "list", before: "⟦milk\nbread⟧", after: "- ⟦milk\n- bread⟧", back: true },
                { id: "list", before: "mi¦lk", after: "- mi¦lk", back: true },
                { id: "list", before: "¦", after: "- ¦", back: true },
                { id: "tick", before: "¦", after: "- [ ] ¦", back: true },
                { id: "numbers", before: "¦", after: "1. ¦", back: true },
                { id: "heading2", before: "¦", after: "## ¦", back: true },
                { id: "tick", before: "⟦milk\n\nbread⟧", after: "- [ ] ⟦milk\n\n- [ ] bread⟧", back: true },
                { id: "tick", before: "- mi¦lk", after: "- [ ] mi¦lk" },
                { id: "tick", before: "* mi¦lk", after: "* [ ] mi¦lk" },
                { id: "tick", before: "1. mi¦lk", after: "1. [ ] mi¦lk" },
                { id: "tick", before: "⟦- [x] milk\n- bread⟧", after: "⟦- [x] milk\n- [ ] bread⟧" },
                { id: "tick", before: "- [x] mi¦lk", after: "mi¦lk" },
                { id: "tick", before: "- [-] mi¦lk", after: "mi¦lk" },
                { id: "list", before: "- [x] mi¦lk", after: "- mi¦lk" },
                { id: "list", before: "⟦1. a\n2. b⟧", after: "⟦- a\n- b⟧" },
                { id: "numbers", before: "⟦- a\n- b⟧", after: "⟦1. a\n2. b⟧" },
                { id: "numbers", before: "3. a\nb¦", after: "3. a\n4. b¦" },
                // A line that ends the selection at its start is not in it.
                { id: "list", before: "⟦a\n⟧b", after: "- ⟦a\n\n⟧b" },
                // What is under an item stays under it, past the selection too.
                { id: "numbers", before: "- a¦\n\nx", after: "1. a¦\n\nx" },
                { id: "numbers", before: "- a¦\n  - b\n    c\n\n  d\ne", after: "1. a¦\n   - b\n     c\n\n   d\ne" },
                { id: "numbers", before: "⟦- a\n  - b\n- c⟧\n  - d", after: "⟦1. a\n   1. b\n2. c⟧\n   - d" },
                { id: "list", before: "⟦1. a\n   1. b⟧", after: "⟦- a\n  - b⟧" },
                // Words above and below are kept out of the list.
                { id: "tick", before: "To bring:\nmi¦lk\nThen home", after: "To bring:\n\n- [ ] mi¦lk\n\nThen home" },
                { id: "list", before: "- a\nb¦\n- c", after: "- a\n- b¦\n- c" },

                { id: "heading1", before: "Ti¦tle", after: "# Ti¦tle", back: true },
                { id: "heading3", before: "# Ti¦tle", after: "### Ti¦tle" },
                { id: "heading1", before: "- Ti¦tle", after: "# Ti¦tle" },
                { id: "list", before: "## Ti¦tle", after: "- Ti¦tle" },
                { id: "list", before: "> ¦a", after: "> - ¦a", back: true },
                { id: "list", before: "#tag¦", after: "- #tag¦", back: true },

                { id: "link", before: "see ⟦the page⟧ now", after: "see [the page](¦) now" },
                { id: "link", before: "see pa¦ge.", after: "see [page](¦)." },
                { id: "link", before: "see ¦", after: "see [¦]()" },
                { id: "link", before: "⟦https://example.org/a_(b)⟧", after: "[¦](https://example.org/a_(b))" },
                { id: "link", before: "at https://exam¦ple.org/a", after: "at [¦](https://example.org/a)" },
                { id: "link", before: "⟦https://example.org/a)b⟧", after: "[¦](<https://example.org/a)b>)" },
                { id: "link", before: "see [the pa¦ge](https://example.org) now", after: "see ⟦the page⟧ now" },
                { id: "link", before: "[a](x)[b¦](y)", after: "[a](x)⟦b⟧" },
                { id: "link", before: "- ⟦call\nwrite⟧", after: "- [call](¦)\nwrite" },
                { id: "link", before: "- ¦", after: "- [¦]()" }
            ].map(row => Object.assign({ tag: row.id + ": " + row.before.replace(/\n/g, "⏎") }, row))
        }
        function test_actions(data) {
            compare(act(data.id, data.before), data.after)
            if (data.back)
                compare(act(data.id, data.after), data.before, "asked again")
        }

        function test_enter_data() {
            return [
                { before: "- milk¦", after: "- milk\n- ¦" },
                { before: "- mi¦ lk", after: "- mi\n- ¦lk" },
                { before: "9. a¦", after: "9. a\n10. ¦" },
                { before: "1) a¦", after: "1) a\n2) ¦" },
                { before: "- [x] milk¦\n- [ ] b", after: "- [x] milk\n- [ ] ¦\n- [ ] b" },
                { before: "  * a¦", after: "  * a\n  * ¦" },
                { before: "> - a¦", after: "> - a\n> - ¦" },
                // An item without words: out a level, then out of the list.
                { before: "- a\n  - ¦", after: "- a\n- ¦" },
                { before: "4. a\n   - b\n   - ¦", after: "4. a\n   - b\n5. ¦" },
                { before: "- a\n- [ ] ¦", after: "- a\n¦" },
                { before: "- ¦\nb", after: "¦\nb" },
                // A plain new line.
                { before: "words¦", after: "nothing" },
                { before: "-¦ a", after: "nothing" },
                { before: "-5 degrees¦", after: "nothing" },
                { before: "**a**¦", after: "nothing" },
                { before: "```\n- a¦", after: "nothing" },
                { before: "- - -¦", after: "nothing" }
            ].map(row => Object.assign({ tag: row.before.replace(/\n/g, "⏎") }, row))
        }
        function test_enter(data) {
            const from = read(data.before)
            compare(done(from, actions.enter(from.text, from.start)), data.after)
        }
        function test_a_line_under_an_item() {
            for (const [before, after] of [["- [ ] milk¦", "- [ ] milk\n  ¦"], ["10. a¦", "10. a\n    ¦"], ["words¦", "nothing"]]) {
                const from = read(before)
                compare(done(from, actions.lineUnder(from.text, from.start, from.end)), after)
            }
        }

        // Any text, any selection: only marks, spaces and line ends are added or taken, so that
        // every word stays, in its order; and the selection stays within the text.
        function test_no_word_is_lost() {
            const bits = ["- ", "1. ", "[ ] ", "[x] ", "**", "*", "_", "~~", "`", "\n", "\n\n", "  ", "    ", "\t", "a", "mot", "é\u0301t", "\u00a0", "\u202f!", "😀", "# ", "> ", "(", ")", "[", "](", "\\", "https://e.org", "l’eau", "12", "."]
            let seed = 7
            const next = n => {
                seed = (seed * 1103515245 + 12345) % 2147483648
                return Math.floor(seed / 65536) % n
            }
            const words = text => text.replace(/^[ \t>]*(?:\d{1,9}[.)](?=\s|$))/gm, "").replace(/[\s#*_~\-\[\]()<>x`\d.]/g, "")
            for (let turn = 0; turn < 4000; ++turn) {
                let text = ""
                for (let n = next(14); n >= 0; --n)
                    text += bits[next(bits.length)]
                const a = next(text.length + 1)
                const b = next(3) === 0 ? a : next(text.length + 1)
                for (const id of actions.all) {
                    const change = actions.change(id, text, a, b)
                    if (change === null)
                        continue
                    const after = text.slice(0, change.from) + change.insert + text.slice(change.to)
                    const say = id + " " + JSON.stringify([text, a, b, after])
                    // A link taken off leaves its address.
                    if (id !== "link")
                        compare(words(after), words(text), say)
                    verify(0 <= change.start && change.start <= change.end && change.end <= after.length, say)
                    verify(change.from <= change.to && change.to <= text.length, say)
                }
                const entered = actions.enter(text, a)
                if (entered !== null)
                    compare(words(text.slice(0, entered.from) + entered.insert + text.slice(entered.to)), words(text))
            }
        }
    }
}

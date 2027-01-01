// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Sioul as the one side card sees it (ThingCard.qml; tst_cardunity.qml, tst_rowheights.qml,
// tst_typing.qml), in the words of a language: every type's card answered from its own table
// in sheets.rs.

import QtQuick

QtObject {
    id: stand

    // A catalog's simple messages (as tst_formwidths.qml reads them): the card measured in the
    // words it really shows, English and French, where a longer word could move a part.
    function catalog(lang) {
        const file = new XMLHttpRequest()
        file.open("GET", Qt.resolvedUrl("../../../sioul-core/locales/" + lang + "/sioul.ftl"), false)
        file.send()
        const words = {}
        let key = ""
        for (const line of file.responseText.split("\n")) {
            const said = /^([a-z0-9][a-z0-9-]*) = ?(.*)$/.exec(line)
            if (said) {
                key = said[1]
                words[key] = said[2]
            } else if (key !== "" && /^\s+[^.\s*[]/.test(line) && words[key] === "") {
                words[key] = line.trim()
            } else if (!/^\s/.test(line)) {
                key = ""
            }
        }
        return words
    }

    readonly property var french: stand.catalog("fr")
    readonly property var english: stand.catalog("en")

    // Every type's side card (ThingCard.qml), each opened by itself from its type's table as
    // sheets.rs writes it (card-unity §4.1: a type added to `thingKinds` is measured with no
    // change here): the table read from the source, the card answered as `things::card` does,
    // its asked field « A calm title ».
    function sheetsOf() {
        const file = new XMLHttpRequest()
        file.open("GET", Qt.resolvedUrl("../../../sioul-core/src/sheets.rs"), false)
        file.send()
        const out = {}
        const blocks = /const [A-Z]+: Sheet = Sheet \{([\s\S]*?)\n\};/g
        let block
        while ((block = blocks.exec(file.responseText)) !== null) {
            const body = block[1]
            const kind = /kind: "([a-z-]+)"/.exec(body)[1]
            const spots = []
            const calls = /\basked\("([^"]+)", "([^"]+)"\)|\b(pill|detail)\("([^"]+)", (\w+), "([^"]+)", "([^"]*)"\)|\bblock\("([^"]+)", (\w+), "([^"]+)"\)|\bspot\("([^"]+)", Place::(\w+), (\w+), "([^"]+)", "([^"]*)", (true|false)\)/g
            let call
            while ((call = calls.exec(body)) !== null) {
                if (call[1] !== undefined)
                    spots.push({ field: call[1], place: "asked", editor: "line", word: call[2], from: "", only_new: false })
                else if (call[3] !== undefined)
                    spots.push({ field: call[4], place: call[3], editor: call[5].toLowerCase(), word: call[6], from: call[7], only_new: false })
                else if (call[8] !== undefined)
                    spots.push({ field: call[8], place: "block", editor: call[9].toLowerCase(), word: call[10], from: "", only_new: false })
                else
                    spots.push({ field: call[11], place: call[12].toLowerCase(), editor: call[13].toLowerCase(), word: call[14], from: call[15], only_new: call[16] === "true" })
            }
            out[kind] = { kind: kind, "new": /new_word: "([^"]+)"/.exec(body)[1], spots: spots.filter(s => !s.only_new).map(s => Object.assign({ on: null, off: null }, s)), presets: {}, blocks: [], reads: [], needs: "" }
        }
        return out
    }

    readonly property var sheets: stand.sheetsOf()

    property var words: stand.english
    property string status: ""

    signal linksChanged
    signal tiesRead
    signal answered(string key, string answer)
    signal thingWritten(string token, string answer)
    signal thingMade(string token, string answer)

    function text(key) {
        const said = stand.words[key]
        return said === undefined ? key : said
    }
    function textWith(key, name, value) { return stand.text(key) }
    function textCounted(key, n) { return stand.text(key) }
    function textArgs(key, args) { return stand.text(key) }
    function viewFlag(name) { return false }
    function related(uri) { return "[]" }
    function copyText(text) { return true }
    // The card as `things::card` answers it: its sheet, its asked field, nothing else said.
    function ask(kind, json) {
        const asked = JSON.parse(json || "{}")
        const sheet = stand.sheets[asked.kind]
        if (kind !== "thing-card" || !sheet)
            return ""
        const view = Object.assign({}, sheet, { "new": stand.text(sheet["new"]), spots: sheet.spots.map(s => Object.assign({}, s, { word: stand.text(s.word) })) })
        const record = {}
        // Its title: its field asked, or a type's title when that field is a new one's only (a
        // bookmark's address, `things::title_of`).
        record[(sheet.spots.find(s => s.place === "asked") || { field: "title" }).field] = "A calm title"
        return JSON.stringify({ kind: asked.kind, id: asked.id, uri: "sioul:" + asked.kind + "/" + asked.id, title: "A calm title", sheet: view, shown: {}, record: record, options: {}, making: false })
    }
}

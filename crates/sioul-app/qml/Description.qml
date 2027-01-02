// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The notes of a task or an event, read (docs/tasks.md): their Markdown
// drawn in Rust (description::description_html), whoever wrote them, an
// invitation's sender too. HTML in them shows as
// words, no picture is drawn and nothing is fetched; a web link opens in the
// browser, an address in a new message, a link to a thing of Sioul's in its
// own view. A link whose words show where it leads opens at once; words that
// hide it, and where it leads is said under the notes first: under the pointer
// on a computer, after a first tap on a touch screen, with « Open » beside it.
// Your own notes' checklist is ticked here (docs/tasks.md, "Checklists"): a
// tap on a box, or anywhere on its item's words (BoxTap.qml), ticks it or
// takes the tick away; its menu (a right click, a long press) says done, to
// do, or not needed this time.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: notes

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The window (main.qml): an address opens a new message there.
    required property var window
    // The notes as written, in Markdown.
    property string markdown: ""
    // How a web link opens: in the browser, never fetched by Sioul (a test puts its own).
    property var opener: url => Qt.openUrlExternally(url)
    // The link under the pointer, or the one tapped once: said before it opens.
    property string pointed: ""
    // It was said by a tap, no pointer over it: « Open » shows beside it.
    property bool told: false
    // What is drawn, for the window's tests.
    readonly property alias drawn: words.text
    // The notes are yours to tick: each box of their checklist a link (`sioul-check:<line>`).
    property bool tickable: false
    // The line of the box whose menu is open.
    property int menuLine: -1
    // An item can be made a task of its own; a step of the task the notes are of.
    property bool converts: false
    property bool steps: false
    // The longest line the notes are given, about 75 characters of their font: a
    // card made wide (CardEdge.qml) keeps its notes at a measure that reads.
    readonly property real measure: Math.ceil(75 * reading.averageCharacterWidth)

    // An item of the checklist, by its line in the notes: "toggle", "done", "open" or "skipped".
    signal check(int line, string state)
    // An item made a step ("step") or a task ("task"), by its line.
    signal convert(int line, string to)
    // A double tap on the words, outside a box or a link (a card writes its notes then: CardNotes.qml).
    signal plainDoubleTap

    spacing: 4

    // Whether every link of the notes to this address shows it in its words: the address whole,
    // or its host alone. Never with a name before the host ("site@elsewhere"), which misleads.
    function shows(url) {
        const bare = words => words.trim().replace(/^[a-z]+:(\/\/)?/i, "").replace(/^www\./i, "").replace(/\/$/, "").toLowerCase()
        const plain = html => html.replace(/<[^>]*>/g, "").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"').replace(/&#x27;|&#39;/g, "'").replace(/&amp;/g, "&")
        const host = /^https?:\/\/([^\/?#]*)/i.exec(url)
        if (host && host[1].indexOf("@") >= 0)
            return false
        let found = false
        const anchors = /<a\s[^>]*href="([^"]*)"[^>]*>([\s\S]*?)<\/a>/g
        for (let a = anchors.exec(notes.drawn); a !== null; a = anchors.exec(notes.drawn)) {
            if (plain(a[1]) !== url)
                continue
            const words = bare(plain(a[2]))
            if (words !== bare(url) && !(host && words === bare(host[1])))
                return false
            found = true
        }
        return found
    }

    // A link of the notes: a thing of Sioul's, the web, an address or a number, and nothing else.
    // One whose words hide where it leads is said first; the next activation opens it.
    function follow(link) {
        const url = String(link)
        // A box: ticked at once, nothing opened.
        if (notes.tickable && /^sioul-check:\d+$/.test(url)) {
            notes.check(Number(url.slice("sioul-check:".length)), "toggle")
            return
        }
        if (/^(sioul:[a-z-]+\/|mid:)/.test(url)) {
            notes.window.openThing({ uri: url, kind: "", key: "", title: "" }, true)
            return
        }
        if (!/^(https?|mailto|tel):/i.test(url))
            return
        if (notes.pointed !== url && !notes.shows(url)) {
            notes.pointed = url
            notes.told = true
            return
        }
        if (/^mailto:/i.test(url))
            notes.window.writeTo(notes.address(url))
        else if (notes.opener(url) === false)
            notes.sioul.status = notes.sioul.textWith("link-not-opened", "address", url)
    }

    // The address of a mailto: link, without what it asks to write.
    function address(url) {
        const raw = url.slice("mailto:".length).split("?")[0]
        try {
            return decodeURIComponent(raw)
        } catch (malformed) {
            return raw
        }
    }

    // Whether a link is a box of your own checklist.
    function isBox(link) {
        return notes.tickable && /^sioul-check:\d+$/.test(String(link))
    }

    // A box's menu, when the press is on one.
    function boxMenu(link) {
        if (!notes.isBox(link))
            return false
        notes.menuLine = Number(String(link).slice("sioul-check:".length))
        boxActions.popup()
        return true
    }

    onMarkdownChanged: notes.pointed = ""

    FontMetrics {
        id: reading

        font.family: notes.theme.readingFamily || notes.theme.windowFamily || Application.font.family
        font.pixelSize: notes.theme.readingSize
    }

    TextEdit {
        id: words

        Layout.fillWidth: true
        // Its own width, not its text's: it wraps on a phone; at most a line that reads (`measure`).
        Layout.preferredWidth: 120
        Layout.maximumWidth: notes.measure
        readOnly: true
        selectByMouse: true
        textFormat: TextEdit.RichText
        wrapMode: TextEdit.Wrap
        // Links in the theme's colour: rich text would draw them pure blue. Lines get air.
        // Boxes in the words' colour, without a line under them; links in the theme's.
        // rich on purpose: Markdown made HTML in Rust (description::description_html): HTML written in it shows as words, no picture, links to the web, an address, a number or a thing of Sioul's only, boxes that tick.
        text: notes.markdown.trim() === "" ? "" : notes.theme.spaced(notes.sioul.descriptionHtml(notes.markdown, notes.tickable).replace(/<a href="sioul-check:/g, '<a style="text-decoration:none; color:' + notes.theme.text + '" href="sioul-check:').replace(/<a href=/g, '<a style="color:' + notes.theme.accent + '" href='))
        color: notes.theme.text
        selectionColor: notes.theme.accent
        selectedTextColor: notes.theme.accentText
        font.family: notes.theme.readingFamily || notes.theme.windowFamily || Application.font.family
        font.pixelSize: notes.theme.readingSize
        onLinkActivated: link => notes.follow(link)
        onLinkHovered: link => {
            notes.pointed = link
            notes.told = false
        }

        HoverHandler {
            cursorShape: words.hoveredLink !== "" ? Qt.PointingHandCursor : Qt.IBeamCursor
        }
        // A tap on an item's words, away from its box and any link, ticks its box (TODO 16af).
        BoxTap {
            objectName: "descriptionBoxTap"
            enabled: notes.tickable
            onBox: link => notes.follow(link)
        }
        TapHandler {
            acceptedButtons: Qt.RightButton
            // A touch has no buttons: on a touch screen, the long press below.
            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
            onTapped: eventPoint => notes.boxMenu(words.linkAt(eventPoint.position.x, eventPoint.position.y))
        }
        // A double tap outside a box or a link: said, for a card that writes its notes in place.
        TapHandler {
            onDoubleTapped: eventPoint => {
                if (words.linkAt(eventPoint.position.x, eventPoint.position.y) === "")
                    notes.plainDoubleTap()
            }
        }
        TapHandler {
            id: boxHold

            acceptedDevices: PointerDevice.TouchScreen
            onLongPressed: {
                const link = words.linkAt(boxHold.point.position.x, boxHold.point.position.y)
                // Where the finger is (main.qml's menuAt), before the menu opens.
                const window = notes.Window.window
                if (notes.isBox(link) && window && "menuAt" in window)
                    window.menuAt = boxHold.point.scenePosition
                notes.boxMenu(link)
            }
        }
    }
    // A box's menu: done, to do, not needed this time.
    SioulMenu {
        id: boxActions

        objectName: "descriptionBoxMenu"

        MenuItem {
            text: notes.sioul.text("checklist-done")
            onTriggered: notes.check(notes.menuLine, "done")
        }
        MenuItem {
            text: notes.sioul.text("checklist-open")
            onTriggered: notes.check(notes.menuLine, "open")
        }
        MenuItem {
            text: notes.sioul.text("checklist-skipped")
            onTriggered: notes.check(notes.menuLine, "skipped")
        }
        MenuSeparator {
            visible: notes.converts
        }
        MenuItem {
            visible: notes.converts && notes.steps
            height: visible ? implicitHeight : 0
            text: notes.sioul.text("checklist-to-step")
            onTriggered: notes.convert(notes.menuLine, "step")
        }
        MenuItem {
            visible: notes.converts
            height: visible ? implicitHeight : 0
            text: notes.sioul.text("checklist-to-task")
            onTriggered: notes.convert(notes.menuLine, "task")
        }
    }
    RowLayout {
        visible: notes.pointed !== ""
        Layout.fillWidth: true
        spacing: 6

        Label {
            objectName: "descriptionLink"
            visible: notes.pointed !== ""
            Layout.fillWidth: true
            Layout.preferredWidth: 0
            text: notes.sioul.textWith("ui-link", "url", notes.pointed)
            textFormat: Text.PlainText
            elide: Text.ElideMiddle
            font.pixelSize: 12
            color: notes.theme.muted
        }
        Button {
            objectName: "descriptionLinkOpen"
            visible: notes.told && notes.pointed !== ""
            flat: true
            text: notes.sioul.text("ui-open")
            onClicked: notes.follow(notes.pointed)
        }
    }
}

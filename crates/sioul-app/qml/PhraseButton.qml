// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Sentence ▾ », where one writes (a mail, a letter, a text): the ready sentences kept as notes
// (docs/written-kit.md), one press puts one where the cursor is, its inserts filled. Hidden while
// there is none. It also holds the sheet « How to communicate with me » for the page's own menu of
// attachments: whether there is one, whether nobody written to is known yet, and its PDF made.
// Read and made off the window's thread (`actOff` "written-kit", `writtenkit::call`).

import QtQuick
import QtQuick.Controls.Basic

Button {
    id: button

    required property var sioul
    required property var theme
    // Whom it is written to, as typed: the sheet is offered first to someone not known yet.
    property string to: ""
    // What fills the sentence: {draft: a mail's id, account, name: theirs}.
    property var about: ({})
    property var kit: ({})
    readonly property bool sheet: button.kit.sheet !== undefined && button.kit.sheet.there === true
    readonly property bool first: button.sheet && button.kit.first === true

    // A sentence to put where the cursor is; `toFill`: what its « … » wait for, "" for nothing.
    signal picked(string text, string toFill)
    signal failed(string problem)

    objectName: "phraseButton"
    visible: (button.kit.list || []).length > 0
    text: button.sioul.text("written-phrase") + " ▾"
    ToolTip.visible: button.hovered
    ToolTip.delay: 600
    ToolTip.text: button.sioul.text("written-phrase-help")
    Accessible.name: button.sioul.text("written-phrase")
    Accessible.description: button.sioul.text("written-phrase-help")
    // Read again at each press: a sentence written a moment ago in the notes is in the list.
    onClicked: button.read(() => menu.popup(button, 0, button.height))

    // Its lines, for a test to press.
    readonly property alias choices: menu

    readonly property ActsOff acts: ActsOff {
        sioul: button.sioul
    }

    function ask(verb, args, then) {
        const asked = Object.assign({ verb: verb }, args)
        button.acts.act("written-kit", asked, () => button.sioul.writtenKit ? button.sioul.writtenKit(JSON.stringify(asked)) : "{}", then)
    }

    function read(then) {
        button.ask("read", { to: button.to }, answer => {
            button.kit = answer
            if (then)
                then()
        })
    }

    function pick(path) {
        button.ask("phrase", Object.assign({}, button.about, { path: path }), answer => {
            if ((answer.problem || "") !== "")
                button.failed(answer.problem)
            else if ((answer.text || "") !== "")
                button.picked(answer.text, answer.said || "")
        })
    }

    // The sheet printed as a PDF: `then(its address)`.
    function printSheet(then) {
        button.ask("sheet", { account: button.about.account || "" }, answer => {
            if ((answer.problem || "") !== "")
                button.failed(answer.problem)
            else if ((answer.file || "") !== "")
                then(button.theme.fileUrl(answer.file))
        })
    }

    // Puts `text` in `area` where its cursor is; its first « … » to fill selected, to be typed over.
    function put(area, text, toFill) {
        const at = area.cursorPosition
        area.insert(at, text)
        button.stand(area, at, text, toFill)
    }
    function stand(area, at, text, toFill) {
        area.forceActiveFocus()
        const gap = toFill !== "" ? text.indexOf("…") : -1
        if (gap >= 0)
            area.select(at + gap, at + gap + 1)
        else
            area.cursorPosition = at + text.length
    }

    Component.onCompleted: button.read(null)
    onToChanged: later.restart()

    readonly property Timer later: Timer {
        interval: 400
        onTriggered: button.read(null)
    }

    // Set up, or its folder changed, in « Your details » or on another device.
    readonly property Connections heard: Connections {
        target: button.sioul
        ignoreUnknownSignals: true

        function onConfigChanged(kind) {
            button.read(null)
        }
    }

    // On a phone, one of them shown in large letters instead of written (ShowWords.qml).
    property bool shows: Qt.platform.os === "android"
    function show() {
        if (button.showing.item === null)
            button.showing.setSource("ShowWords.qml", { parent: button.Overlay.overlay, sioul: button.sioul, theme: button.theme })
        button.showing.item.begin()
    }
    readonly property Loader showing: Loader {
    }

    SioulMenu {
        id: menu

        Instantiator {
            model: button.kit.list || []

            delegate: MenuItem {
                id: line

                required property var modelData

                objectName: "phraseLine"
                // "&" marks a shortcut in a menu: "&&" is one.
                text: button.theme.plain(line.modelData.name.replace(/&/g, "&&"))
                onTriggered: button.pick(line.modelData.path)
            }
            onObjectAdded: (index, object) => menu.insertItem(index, object)
            onObjectRemoved: (index, object) => menu.removeItem(object)
        }
        Instantiator {
            model: button.shows ? 1 : 0

            delegate: MenuItem {
                objectName: "phraseShow"
                text: button.sioul.text("written-show")
                onTriggered: button.show()
            }
            onObjectAdded: (index, object) => menu.addItem(object)
            onObjectRemoved: (index, object) => menu.removeItem(object)
        }
    }
}

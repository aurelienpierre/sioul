// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « In writing » in « Your details » (docs/written-kit.md): the note that says how to communicate
// with the person, and the folder of their ready sentences, each opened in the notes or chosen
// again; « Set up… » while there is neither. Shown by PersonBlock.qml on one's own page.
// Read and written off the window's thread (`actOff` "written-kit", `writtenkit::call`).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: kit

    required property var sioul
    required property var theme
    required property var window
    // {notes, set, sheet, phrases, list, folder…} (`writtenkit::shown`); null before it is read.
    property var shown: null
    // The field open: "start", "sheet" or "phrases"; "" for none.
    property string asking: ""
    property string said: ""
    property string problem: ""

    objectName: "writtenKit"
    spacing: kit.theme.rowGap
    visible: kit.shown !== null

    readonly property ActsOff acts: ActsOff {
        sioul: kit.sioul
    }

    function ask(verb, args, then) {
        const asked = Object.assign({ verb: verb }, args)
        kit.acts.act("written-kit", asked, () => kit.sioul.writtenKit ? kit.sioul.writtenKit(JSON.stringify(asked)) : "{}", answer => {
            if (answer.sheet === undefined)
                return
            kit.shown = answer
            if (then)
                then(answer)
        })
    }

    function open(what) {
        kit.said = ""
        kit.problem = ""
        kit.asking = kit.asking === what ? "" : what
        if (kit.asking === "")
            return
        place.text = what === "start" ? kit.shown.folder : (kit.shown[what].path || "")
        place.forceActiveFocus()
    }

    // The field's answer: written, or what stops it said and the field left open.
    function done() {
        const what = kit.asking
        if (what === "")
            return
        const then = answer => {
            kit.said = answer.said || ""
            kit.problem = answer.problem || ""
            if (kit.problem === "")
                kit.asking = ""
        }
        if (what === "start")
            kit.ask("start", { folder: place.text }, then)
        else
            kit.ask("choose", { part: what, path: place.text }, then)
    }

    Component.onCompleted: kit.ask("read", {}, null)

    Connections {
        target: kit.sioul
        ignoreUnknownSignals: true

        function onConfigChanged(kind) {
            kit.ask("read", {}, null)
        }
        function onNotesChanged() {
            kit.ask("read", {}, null)
        }
    }

    Label {
        Layout.fillWidth: true
        Layout.topMargin: kit.theme.rowGap
        text: kit.sioul.text("written-title")
        wrapMode: Text.Wrap
        font.weight: Font.DemiBold
        color: kit.theme.text
    }
    Label {
        Layout.fillWidth: true
        text: kit.sioul.text("written-help")
        wrapMode: Text.Wrap
        font.pixelSize: 13
        color: kit.theme.muted
    }

    Label {
        visible: kit.shown !== null && !kit.shown.set
        Layout.fillWidth: true
        text: kit.sioul.text(kit.shown !== null && kit.shown.notes ? "written-none" : "written-no-notes")
        wrapMode: Text.Wrap
        color: kit.theme.muted
    }

    // The two parts, each with where it is, opened or chosen again.
    Repeater {
        model: kit.shown !== null && kit.shown.notes && kit.shown.set ? ["sheet", "phrases"] : []

        delegate: ColumnLayout {
            id: part

            required property string modelData
            readonly property var it: kit.shown[part.modelData] || ({})
            readonly property bool gone: (part.it.path || "") !== "" && !part.it.there

            objectName: "writtenPart_" + part.modelData
            Layout.fillWidth: true
            spacing: kit.theme.labelGap

            Label {
                Layout.fillWidth: true
                text: kit.sioul.text("written-" + part.modelData)
                wrapMode: Text.Wrap
                color: kit.theme.text
            }
            Label {
                objectName: "writtenWhere"
                Layout.fillWidth: true
                text: {
                    if ((part.it.path || "") === "")
                        return kit.sioul.text("written-none")
                    if (part.gone)
                        return kit.theme.plain(kit.sioul.textWith("written-not-there", "path", part.it.path))
                    return part.modelData === "phrases" ? part.it.path + " · " + kit.theme.plain(kit.sioul.textCounted("written-phrases-count", part.it.count)) : part.it.path
                }
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: part.gone ? kit.theme.warm : kit.theme.muted
            }
            Flow {
                Layout.fillWidth: true
                spacing: kit.theme.rowGap

                Button {
                    objectName: "writtenOpen"
                    visible: part.modelData === "sheet" && part.it.there === true
                    flat: true
                    text: kit.sioul.text("written-open")
                    Accessible.description: kit.sioul.text("written-sheet")
                    onClicked: kit.window.openThing({ kind: "note", uri: part.it.uri, key: part.it.path, title: kit.sioul.text("written-sheet") })
                }
                Button {
                    objectName: "writtenChoose"
                    flat: true
                    text: kit.sioul.text("written-choose")
                    Accessible.description: kit.sioul.text("written-" + part.modelData)
                    onClicked: kit.open(part.modelData)
                }
            }
        }
    }

    // On a phone: one of them alone on the screen, in large letters (ShowWords.qml).
    property bool shows: Qt.platform.os === "android"
    Loader {
        id: showing

        visible: false
    }
    Button {
        objectName: "writtenShow"
        visible: kit.shows && kit.shown !== null && (kit.shown.sheet.there === true || (kit.shown.list || []).length > 0)
        flat: true
        text: kit.sioul.text("written-show")
        ToolTip.visible: hovered
        ToolTip.delay: 600
        ToolTip.text: kit.sioul.text("written-show-help")
        Accessible.description: kit.sioul.text("written-show-help")
        onClicked: {
            if (showing.item === null)
                showing.setSource("ShowWords.qml", { parent: kit.Overlay.overlay, sioul: kit.sioul, theme: kit.theme })
            showing.item.begin()
        }
    }

    Button {
        objectName: "writtenStart"
        visible: kit.shown !== null && kit.shown.notes && !(kit.shown.sheet.there && kit.shown.phrases.there) && kit.asking !== "start"
        flat: true
        icon.name: "list-add"
        icon.color: kit.theme.text
        text: kit.sioul.text("written-start")
        onClicked: kit.open("start")
    }

    ColumnLayout {
        visible: kit.asking !== ""
        Layout.fillWidth: true
        spacing: kit.theme.labelGap

        Label {
            id: placeLabel

            Layout.fillWidth: true
            text: kit.asking === "start" ? kit.sioul.text("written-start-folder") : kit.asking !== "" ? kit.sioul.text("written-choose-" + kit.asking) : ""
            wrapMode: Text.Wrap
            color: kit.theme.text
        }
        TextField {
            id: place

            objectName: "writtenPlace"
            Layout.fillWidth: true
            Accessible.name: placeLabel.text
            onAccepted: kit.done()
        }
        Label {
            visible: kit.asking === "start"
            Layout.fillWidth: true
            text: kit.sioul.text("written-start-help")
            wrapMode: Text.Wrap
            font.pixelSize: 13
            color: kit.theme.muted
        }
        Flow {
            Layout.fillWidth: true
            spacing: kit.theme.rowGap

            Button {
                objectName: "writtenDone"
                enabled: kit.asking !== "start" || place.text.trim() !== ""
                text: kit.sioul.text(kit.asking === "start" ? "written-start-do" : "ui-save")
                onClicked: kit.done()
            }
            Button {
                flat: true
                text: kit.sioul.text("ui-cancel")
                onClicked: kit.asking = ""
            }
        }
    }

    Label {
        objectName: "writtenSaid"
        visible: text !== ""
        Layout.fillWidth: true
        text: kit.problem !== "" ? kit.problem : kit.said
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: kit.problem !== "" ? kit.theme.warm : kit.theme.muted
    }
}

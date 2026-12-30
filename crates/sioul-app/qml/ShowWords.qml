// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Show », on a phone (docs/written-kit.md, "Shown instead of said"): one of the ready sentences,
// or the sheet « How to communicate with me », alone on the screen in large letters, for a counter
// or a desk when speaking does not come. First the list, one press each; then the words. Nothing is
// said aloud, kept or sent. Read off the window's thread (`actOff` "written-kit", verb "show").
// Opened from « Sentence ▾ » and from « In writing » on one's own page, which give it the
// window's overlay as its `parent`.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: show

    required property var sioul
    required property var theme
    // {sheet: {path, there}, list: [{path, name}]}, as `writtenkit::shown` gives it.
    property var kit: ({})
    // What is shown; "" while the list is.
    property string words: ""
    property string problem: ""
    readonly property var lines: (show.kit.sheet && show.kit.sheet.there === true ? [{ path: "", name: show.sioul.text("written-sheet") }] : []).concat(show.kit.list || [])

    readonly property ActsOff acts: ActsOff {
        sioul: show.sioul
    }

    function ask(verb, args, then) {
        const asked = Object.assign({ verb: verb }, args)
        show.acts.act("written-kit", asked, () => show.sioul.writtenKit ? show.sioul.writtenKit(JSON.stringify(asked)) : "{}", then)
    }

    function begin() {
        show.words = ""
        show.problem = ""
        show.ask("read", { to: "" }, answer => {
            show.kit = answer
            show.open()
        })
    }

    function pick(path) {
        show.ask("show", { path: path }, answer => {
            show.problem = answer.problem || ""
            show.words = answer.text || ""
            scroll.contentY = 0
        })
    }

    objectName: "showWords"
    modal: true
    width: show.roomWidth - 2 * show.safeGap
    height: show.roomHeight - 2 * show.safeGap
    x: ((parent ? parent.width : 0) - width) / 2
    y: ((parent ? parent.height : 0) - height) / 2

    header: DialogHead {
        sioul: show.sioul
        theme: show.theme
        title: show.sioul.text("written-show")
        onCloseAsked: show.close()
    }

    // Back to the list, always in reach under a long sheet.
    footer: DialogFoot {
        visible: show.words !== ""
        sioul: show.sioul
        theme: show.theme
        cancelText: show.sioul.text("written-show-other")
        cancelName: "showOther"
        onRejected: show.words = ""
    }

    contentItem: Flickable {
        id: scroll

        clip: true
        contentWidth: width
        contentHeight: column.implicitHeight
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {}

        ColumnLayout {
            id: column

            width: scroll.width
            spacing: show.theme.rowGap

            Repeater {
                model: show.words === "" ? show.lines : []

                delegate: Button {
                    id: line

                    required property var modelData

                    objectName: "showLine"
                    Layout.fillWidth: true
                    Layout.minimumHeight: 56
                    text: show.theme.plain(line.modelData.name)
                    onClicked: show.pick(line.modelData.path)
                }
            }
            Label {
                visible: show.problem !== ""
                Layout.fillWidth: true
                text: show.problem
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: show.theme.warm
            }
            // Large, and larger still when the words are few.
            Label {
                objectName: "shownWords"
                visible: show.words !== ""
                Layout.fillWidth: true
                Layout.topMargin: show.theme.rowGap
                text: show.words
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: show.words.length > 240 ? 26 : 38
                color: show.theme.text
            }
        }
    }
}

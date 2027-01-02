// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The formatting bar of a Markdown text, above its field (MarkdownField.qml), the same in every
// card, dialog and page that writes Markdown. One row, whatever the width: each action by its
// word, drawn as it acts, and those that do not fit under ⋮. It is there as long as the field can
// be written, so that nothing moves as the field takes or leaves the keyboard. Where the page
// scrolls, it stays at the top of the view as long as its text is in sight (`pinned`).
//
// A press keeps the keyboard in the field: a phone's stays up, and the selection with it. By keys,
// Shift+Tab from the text comes to the bar, one stop, its actions by the arrows; Enter or Space
// does one and goes back to the text, as Tab and Escape do.
//
//     MarkdownBar {
//         sioul: card.sioul
//         theme: card.theme
//         field: notes
//     }

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic

Item {
    id: bar

    // Sioul's backend (backend.rs): its words in your language.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The MarkdownField it formats.
    required property var field
    // The actions this text's reader does not draw, left out (a letter's strike-through).
    property var without: []
    readonly property var offered: bar.field ? bar.field.formats.all.filter(id => bar.without.indexOf(id) < 0) : []

    // How many fit beside ⋮, all of them when they fit without it.
    readonly property int fitting: {
        const widths = []
        for (let i = 0; i < buttons.count; ++i) {
            const button = buttons.itemAt(i)
            if (button === null)
                return 0
            widths.push(button.wanted + row.spacing)
        }
        const all = widths.reduce((sum, one) => sum + one, 0)
        if (all - row.spacing <= row.width)
            return widths.length
        let used = more.wanted
        let n = 0
        while (n < widths.length && used + widths[n] <= row.width) {
            used += widths[n]
            n += 1
        }
        return n
    }
    readonly property bool cut: bar.fitting < bar.offered.length

    // The one stop of the keyboard in the bar; the count is ⋮.
    property int current: 0
    readonly property bool held: bar.holder !== null
    property Item holder: null
    // The keyboard going from one action to the next, by the arrows.
    property bool moving: false

    // The scrolled area around it, if any.
    property Flickable around: null
    // How far down it is drawn to stay in sight, its text's last line never hidden.
    readonly property real pinned: {
        const view = bar.around
        if (view === null || !bar.visible || !bar.field)
            return 0
        // Read again as the page scrolls and grows.
        const top = view.contentY + 0 * (view.contentHeight + bar.field.height + bar.y)
        const own = bar.mapToItem(view.contentItem, 0, 0).y
        const room = bar.field.mapToItem(view.contentItem, 0, bar.field.height).y - own - 2 * bar.height
        return Math.max(0, Math.min(top - own, room))
    }

    function find() {
        for (let item = bar.parent; item !== null; item = item.parent)
            if (item instanceof Flickable) {
                bar.around = item
                return
            }
        bar.around = null
    }
    function act(id) {
        bar.field.act(id)
        // The keyboard is the text's: what is typed next goes there, and Undo is its own.
        if (!bar.field.activeFocus)
            bar.field.forceActiveFocus(Qt.OtherFocusReason)
    }
    // Words that are drawn as plain text, and never as a mnemonic.
    function word(id) {
        return bar.sioul.text("text-format-" + id)
    }
    function sign(id) {
        return id === "list" ? "•  " : id === "numbers" ? "1.  " : id === "tick" ? "☐  " : ""
    }
    // Its key, said by its tip; "" for an action without one.
    function key(id) {
        return id === "bold" ? "Ctrl+B" : id === "italic" ? "Ctrl+I" : ""
    }
    function goTo(index) {
        const last = bar.cut ? bar.fitting : bar.fitting - 1
        const to = index < 0 ? last : index > last ? 0 : index
        const button = to === bar.fitting ? more : buttons.itemAt(to)
        if (button === null)
            return
        bar.moving = true
        button.forceActiveFocus(Qt.TabFocusReason)
        bar.moving = false
        // Once it holds the keyboard: an item cannot leave the chain of Tab while it does.
        bar.current = to
    }

    Component.onCompleted: bar.find()
    onParentChanged: bar.find()
    onFittingChanged: if (bar.current > bar.fitting) bar.current = 0

    objectName: "markdownBar"
    visible: bar.field !== null && bar.field.visible && bar.field.enabled && !bar.field.readOnly
    implicitHeight: bar.theme.touch ? 44 : 32
    implicitWidth: 120
    // Over the text it stays in sight of.
    z: 1

    Accessible.role: Accessible.ToolBar
    Accessible.name: bar.sioul.text("text-format-bar")

    component Act: BareButton {
        id: button

        property string act: ""
        property int place: 0
        // Its own width: a bare button is else never narrower than a line of a menu.
        readonly property real wanted: Math.ceil(button.implicitContentWidth) + button.leftPadding + button.rightPadding

        width: button.wanted
        height: row.height
        focusPolicy: bar.current === button.place ? Qt.TabFocus : Qt.NoFocus

        Keys.onLeftPressed: bar.goTo(button.place - 1)
        Keys.onRightPressed: bar.goTo(button.place + 1)
        Keys.onEscapePressed: bar.field.forceActiveFocus(Qt.OtherFocusReason)
        Keys.onTabPressed: bar.field.forceActiveFocus(Qt.TabFocusReason)
        Keys.onReturnPressed: button.click()
        Keys.onEnterPressed: button.click()
        // Tab on the way to the text goes to the text: the bar is no stop on the way forward.
        onActiveFocusChanged: {
            if (button.activeFocus)
                bar.holder = button
            else if (bar.holder === button)
                bar.holder = null
            if (button.activeFocus && button.focusReason === Qt.TabFocusReason && !bar.moving)
                bar.field.forceActiveFocus(Qt.TabFocusReason)
        }
    }

    // The keyboard in the text, the menu opened by a press never sees these keys.
    Shortcut {
        sequences: ["Escape", "Back"]
        enabled: menu.visible && !menu.byKeys
        onActivated: menu.close()
        onActivatedAmbiguously: menu.close()
    }

    Rectangle {
        y: bar.pinned
        width: bar.width
        height: bar.height
        color: bar.pinned > 0 ? bar.theme.surface : "transparent"

        Row {
            id: row

            anchors.fill: parent
            spacing: 2

            Repeater {
                id: buttons

                model: bar.offered

                Act {
                    id: one

                    required property string modelData
                    required property int index

                    objectName: "markdown-" + one.modelData
                    act: one.modelData
                    place: one.index
                    visible: one.index < bar.fitting
                    text: bar.sign(one.modelData) + bar.word(one.modelData)
                    font.bold: one.modelData === "bold" || one.modelData.startsWith("heading")
                    font.italic: one.modelData === "italic"
                    font.strikeout: one.modelData === "strike"
                    font.underline: one.modelData === "link"
                    Accessible.name: bar.word(one.modelData)
                    ToolTip.visible: one.hovered && bar.key(one.modelData) !== ""
                    ToolTip.delay: 600
                    ToolTip.text: bar.theme.plain(bar.key(one.modelData))
                    onClicked: bar.act(one.modelData)
                }
            }
            Act {
                id: more

                objectName: "markdownMore"
                place: bar.fitting
                visible: bar.cut
                text: "⋮"
                Accessible.name: bar.sioul.text("text-format-more")
                onClicked: {
                    menu.byKeys = bar.held
                    if (menu.visible)
                        menu.close()
                    else
                        menu.popup(more, 0, more.height)
                }

                SioulMenu {
                    id: menu

                    property bool byKeys: false

                    objectName: "markdownMenu"
                    // Opened by a press, it leaves the keyboard to the text: a phone's stays up.
                    focus: menu.byKeys
                    // Escape is then the shortcut's above, which a pop-up with an Escape of its own would hold back.
                    closePolicy: (menu.byKeys ? Popup.CloseOnEscape : Popup.NoAutoClose) | Popup.CloseOnPressOutsideParent
                    // By keys, on its first line at once.
                    onOpened: if (menu.byKeys) menu.currentIndex = 0
                    onClosed: {
                        if (menu.byKeys)
                            bar.field.forceActiveFocus(Qt.OtherFocusReason)
                        menu.byKeys = false
                    }

                    Instantiator {
                        model: bar.offered.slice(bar.fitting)
                        delegate: MenuItem {
                            required property string modelData

                            objectName: "markdownMenu-" + modelData
                            focusPolicy: menu.byKeys ? Qt.StrongFocus : Qt.NoFocus
                            text: bar.sioul.text("text-format-" + modelData)
                            onTriggered: bar.act(modelData)
                        }
                        onObjectAdded: (index, item) => menu.insertItem(index, item)
                        onObjectRemoved: (index, item) => menu.removeItem(item)
                    }
                }
            }
        }
    }
}

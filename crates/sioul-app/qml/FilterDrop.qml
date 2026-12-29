// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// One filter of a view's head (ViewHead.qml; docs/qt-quick.md, rules 2, 5
// and 14): a drop-down with the filter's icon before its words. At rest it
// says its name ("Domaine", "Catégorie"); set away from the page's usual
// state it says its value in the selected look ("Travail · Démarches"), or
// its name and how many are ticked when the names do not fit ("Catégorie
// (3)"). `alwaysValue` shows the value at rest too (État: "À faire"), plainly
// while it is the usual one.
//
// Several values that can show together (`multi`): a list of checkboxes that
// stays open while you tick, its first line "Tout". Only one at a time: radio
// buttons, the list closing on a choice. Never a menu of buttons. `extras` are checkboxes under a filet
// (the domains' "Selon vos heures"); `manageText` ends a source's list with
// one flat line that opens the page's ⚙ ("Gérer…").
//
//     FilterDrop {
//         sioul: page.sioul
//         theme: page.theme
//         kind: "areas"
//         name: page.sioul.text("area-filter-name-short")
//         multi: true
//         options: [{ id: "work", text: … }, …]
//         chosen: page.display.areas
//         usual: ["work", "admin", "leisure"]
//         onPicked: ids => page.setAreas(ids)
//     }

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Item {
    id: filter

    // The filters' icons (FilterIcons.qml).
    readonly property FilterIcons icons: FilterIcons {}

    required property var sioul
    required property var theme
    // Which filter it is (FilterIcons.qml): "state", "areas", "category", "project", a source…
    property string kind: ""
    // Its name, said at rest.
    property string name: ""
    // Its values, in order: { id, text }, with a `count` the plain list says after them.
    property var options: []
    // Several values ticked together (checkboxes), or one alone (a plain list).
    property bool multi: true
    // The values that show now, by id.
    property var chosen: []
    // The page's usual state: shown, the filter is at rest.
    property var usual: []
    // The value said at rest too (État).
    property bool alwaysValue: false
    // Checkboxes after a filet, each { id, text, checked } (the domains' "Selon vos heures").
    property var extras: []
    // An extra line taking the place of the value when ticked (its words said on the button).
    property string extraShown: ""
    // A source's last line, "Gérer…": "" for none.
    property string manageText: ""
    // Values longer than this say the name and a count instead.
    property int longest: 28

    // The values now shown, by id.
    signal picked(var ids)
    // An extra line ticked or not.
    signal extraToggled(string id, bool on)
    // "Gérer…": the page's ⚙ on the right card.
    signal manage
    // A value's colour swatch pressed (an option with a `colour`: « Temps libre commun »'s people).
    signal swatchPicked(string id)

    // FilterIcons.qml's names of one word, also named here as a table of icons, so that
    // tools/bundle-icons.py and the icons' test read them (one word is read only there).
    readonly property var oneWordIcons: ({ "category": "tag" })
    readonly property alias unfolded: list.opened
    // Set away from the page's usual state.
    readonly property bool isSet: filter.extraShown !== "" || !filter.same(filter.chosen, filter.usual)
    // What the button says.
    readonly property string said: filter.words()

    implicitWidth: button.implicitWidth
    implicitHeight: button.implicitHeight

    // Two sets of ids the same, whatever their order.
    function same(a, b) {
        const x = a || [], y = b || []
        return x.length === y.length && x.every(id => y.indexOf(id) >= 0)
    }

    function textOf(id) {
        const found = filter.options.find(o => o.id === id)
        return found ? String(found.text) : ""
    }

    function words() {
        if (filter.extraShown !== "")
            return filter.extraShown
        if (!filter.isSet && !filter.alwaysValue)
            return filter.name
        const ids = (filter.chosen || []).filter(id => filter.options.some(o => o.id === id))
        if (filter.multi && ids.length === filter.options.length && filter.options.length > 1)
            return filter.sioul.text("view-filter-all")
        if (ids.length === 0)
            return filter.name
        const joined = filter.options.filter(o => ids.indexOf(o.id) >= 0).map(o => String(o.text)).join(" · ")
        if (joined.length > filter.longest && ids.length > 1)
            return filter.sioul.textArgs("view-filter-counted", JSON.stringify({ name: filter.name, n: ids.length }))
        return joined
    }

    // One value ticked or not, in a list with checkboxes.
    function toggle(id, on) {
        const now = (filter.chosen || []).filter(x => x !== id)
        if (on)
            now.push(id)
        filter.picked(filter.options.map(o => o.id).filter(x => now.indexOf(x) >= 0))
    }

    // Every value, or none: the first line "Tout".
    function all(on) {
        filter.picked(on ? filter.options.map(o => o.id) : [])
    }

    // One value alone, in a plain list.
    function pick(id) {
        filter.picked([id])
        list.close()
    }

    function fold() {
        list.close()
    }

    // A page's own button that opens it (the Agenda's « Afficher »): open, it closes; the
    // press outside that closed it a moment ago does not open it again (review 5, R5-8).
    function unfoldOrFold(under) {
        if (list.opened)
            list.close()
        else if (Date.now() - list.closedAt > 300)
            filter.unfold(under)
    }

    // Under its own box, or under `under`, a button of the page's own that opens it (the
    // Agenda's « Afficher », a square button by its role, on a phone its icon alone).
    function unfold(under) {
        const from = under || button
        const at = from.mapToItem(list.parent, 0, from.height)
        list.x = Math.max(list.leftMargin, Math.min(at.x, list.parent.width - list.width - list.rightMargin))
        list.y = at.y + 2
        list.open()
        return list
    }

    DropDown {
        id: button

        objectName: "filter:" + filter.kind
        anchors.fill: parent
        theme: filter.theme
        iconName: filter.oneWordIcons[filter.kind] || filter.icons.of(filter.kind)
        chosen: filter.isSet
        text: filter.theme.plain(filter.said)
        Accessible.name: filter.said === filter.name ? filter.name : filter.name + " : " + filter.said
        onClicked: {
            if (list.opened)
                list.close()
            else if (Date.now() - list.closedAt > 300)
                filter.unfold()
        }
    }

    SafePopup {
        id: list

        property real closedAt: 0

        parent: Overlay.overlay
        modal: false
        focus: true
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        padding: 8
        width: Math.min(Math.max(lines.implicitWidth + 2 * list.padding, 220), (list.parent ? list.roomWidth : 412) - 2 * list.safeGap)
        onClosed: list.closedAt = Date.now()

        background: Rectangle {
            color: filter.theme.surface
            radius: filter.theme.radius
            border.color: filter.theme.line
        }

        contentItem: ColumnLayout {
            id: lines

            spacing: 2

            // "Tout": every value ticked, or none.
            CheckBox {
                id: allBox

                objectName: "filter:" + filter.kind + ":all"
                visible: filter.multi && filter.options.length > 1
                Layout.fillWidth: true
                text: filter.sioul.text("view-filter-all")
                tristate: false
                checked: filter.options.length > 0 && filter.options.every(o => (filter.chosen || []).indexOf(o.id) >= 0)
                onToggled: {
                    filter.all(allBox.checked)
                    allBox.checked = Qt.binding(() => filter.options.length > 0 && filter.options.every(o => (filter.chosen || []).indexOf(o.id) >= 0))
                }
            }
            Rectangle {
                visible: allBox.visible
                Layout.fillWidth: true
                Layout.preferredHeight: 1
                color: filter.theme.line
            }
            Repeater {
                model: filter.multi ? filter.options : []

                delegate: RowLayout {
                    id: line

                    required property var modelData

                    Layout.fillWidth: true
                    spacing: 4

                    CheckBox {
                        id: box

                        objectName: "filter:" + filter.kind + ":" + line.modelData.id
                        Layout.fillWidth: true
                        text: filter.theme.plain(String(line.modelData.text))
                        checked: (filter.chosen || []).indexOf(line.modelData.id) >= 0
                        onToggled: {
                            filter.toggle(line.modelData.id, box.checked)
                            box.checked = Qt.binding(() => (filter.chosen || []).indexOf(line.modelData.id) >= 0)
                        }
                    }
                    // A value's colour (« Temps libre commun »: each person's), pressed to change it.
                    AbstractButton {
                        id: swatch

                        readonly property color color: line.modelData.colour || "transparent"

                        objectName: "swatch:" + filter.kind + ":" + line.modelData.id
                        visible: !!line.modelData.colour
                        Layout.rightMargin: 6
                        Layout.preferredWidth: 22
                        Layout.preferredHeight: 22
                        padding: 3
                        Accessible.name: filter.sioul.textArgs("together-colour", JSON.stringify({ name: String(line.modelData.text) }))
                        onClicked: filter.swatchPicked(line.modelData.id)

                        background: Rectangle {
                            anchors.fill: parent
                            anchors.margins: 3
                            radius: 3
                            color: swatch.color
                            border.width: 1
                            border.color: filter.theme.line
                        }
                    }
                }
            }
            // One value at a time: radio buttons, the one shown ticked (the owner's rule of 22
            // December 2026: a filter's choices are boxes to tick, radios where they exclude
            // each other, never a menu of buttons).
            Repeater {
                model: filter.multi ? [] : filter.options

                delegate: RadioButton {
                    id: one

                    required property var modelData

                    objectName: "filter:" + filter.kind + ":" + one.modelData.id
                    Layout.fillWidth: true
                    // With how many, when it says so (« Alex · 20 »).
                    text: filter.theme.plain(String(one.modelData.text) + (one.modelData.count > 0 ? " · " + one.modelData.count : ""))
                    checked: (filter.chosen || []).indexOf(one.modelData.id) >= 0
                    onClicked: {
                        filter.pick(one.modelData.id)
                        one.checked = Qt.binding(() => (filter.chosen || []).indexOf(one.modelData.id) >= 0)
                    }
                }
            }
            Rectangle {
                visible: filter.extras.length > 0
                Layout.fillWidth: true
                Layout.preferredHeight: 1
                color: filter.theme.line
            }
            Repeater {
                model: filter.extras

                delegate: CheckBox {
                    id: extra

                    required property var modelData

                    objectName: "filter:" + filter.kind + ":" + extra.modelData.id
                    Layout.fillWidth: true
                    text: filter.theme.plain(String(extra.modelData.text))
                    checked: extra.modelData.checked === true
                    onToggled: {
                        filter.extraToggled(extra.modelData.id, extra.checked)
                        extra.checked = Qt.binding(() => extra.modelData.checked === true)
                    }
                }
            }
            Button {
                objectName: "filter:" + filter.kind + ":manage"
                visible: filter.manageText !== ""
                Layout.fillWidth: true
                flat: true
                text: filter.theme.plain(filter.manageText)
                onClicked: {
                    list.close()
                    filter.manage()
                }
            }
        }
    }
}

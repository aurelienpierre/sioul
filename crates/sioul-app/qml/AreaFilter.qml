// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A page's filter by area (docs/areas.md, "A page's filter by area"): a
// drop-down saying what shows ("Admin · Leisure", "All areas") that unfolds three boxes,
// Work, Admin and Leisure, ticked as the hours say until you tick others;
// "As the hours say" sets them back, while your ticks hold; one "?" says how
// it works. Rust keeps the ticks and decides when they end (`areafilter`);
// this lays them out. Mail's All addresses, the Budgets, Projects and Time
// pages use it, and each cell of Settings ▸ Devices (DeviceGrid.qml), where
// the boxes are what comes forward on a device at a time and the way back is
// "As its areas say" (`asHoursText`, `name`). The Agenda's Day and Week use
// it for the steps they draw, every area ticked unless you say: there
// "All areas" (`offersEverything`) ticks the three in one tap. The button is
// the window's drop-down (DropDown.qml): it shows a value chosen in a list.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Item {
    id: filter

    required property var sioul
    required property var theme
    // What Rust says of it (`areafilter::Shown`): {work, admin, leisure, label, own},
    // and `device`, the sentence that says this device keeps areas back now, when it does.
    property var shown: null
    // The "?"'s words: what this page's filter does, once.
    property string help: ""
    // What the "?" says: how the filter works, then, where this device and not
    // the hour is the reason some area is not ticked, the sentence that says so.
    readonly property string helpText: filter.shown && filter.shown.device ? filter.help + "\n\n" + filter.shown.device : filter.help
    // What the way back says: "As the hours say", or a page's own words.
    property string asHoursText: filter.sioul.text("area-filter-as-hours")
    // What a screen reader says of the button, when the page has better
    // words than "What shows: …" (a cell: its device, its time, its areas).
    property string name: ""
    readonly property alias unfolded: list.opened

    // The three areas as they are now ticked, as written ("work+leisure", "" for none).
    signal ticked(string areas)
    // "As the hours say".
    signal asHours
    // "Everything": the three ticked (`offersEverything`).
    signal everything
    // "Everything" offered while some area is not ticked.
    property bool offersEverything: false

    implicitWidth: button.implicitWidth
    implicitHeight: button.implicitHeight

    // One box changed: the three as they now stand, said at once.
    function tick(which, on) {
        const now = { work: !!filter.shown && filter.shown.work === true, admin: !!filter.shown && filter.shown.admin === true, leisure: !!filter.shown && filter.shown.leisure === true }
        now[which] = on
        filter.ticked(["work", "admin", "leisure"].filter(a => now[a]).join("+"))
    }

    // Folded again (the window's pictures).
    function fold() {
        list.close()
    }

    // Unfolded under its button (the window's pictures and tests too); the list, for a picture of it.
    function unfold() {
        const at = button.mapToItem(list.parent, 0, button.height)
        list.x = Math.max(list.leftMargin, Math.min(at.x, list.parent.width - list.width - list.rightMargin))
        list.y = at.y + 2
        list.open()
        return list
    }

    // A value chosen in a list: the window's one drop-down (DropDown.qml), the field's box and ⇕.
    DropDown {
        id: button

        objectName: "areaFilter"
        anchors.fill: parent
        theme: filter.theme
        // The words come from Rust, ours: plain text all the same.
        text: filter.theme.plain(filter.shown ? filter.shown.label : "")
        Accessible.name: filter.name !== "" ? filter.name : filter.sioul.textWith("area-filter-name", "areas", filter.shown ? filter.shown.label : "")
        // A press on it while its list is open closes the list (outside it): that
        // same click does not open it again.
        onClicked: {
            if (list.opened)
                list.close()
            else if (Date.now() - list.closedAt > 300)
                filter.unfold()
        }
    }

    SafePopup {
        id: list

        // How it works, said under the boxes while the "?" is pressed.
        property bool helpShown: false
        // When it last closed (ms), for its button's click.
        property real closedAt: 0

        parent: Overlay.overlay
        modal: false
        focus: true
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        padding: 10
        // Its boxes' width; never past the window less its margins (a phone's 412 points).
        width: Math.min(Math.max(boxes.implicitWidth + 2 * list.padding, 240), (list.parent ? list.roomWidth : 412) - 2 * list.safeGap)
        onClosed: {
            list.helpShown = false
            list.closedAt = Date.now()
        }

        background: Rectangle {
            color: filter.theme.surface
            radius: filter.theme.radius
            border.color: filter.theme.line
        }

        contentItem: ColumnLayout {
            id: boxes

            spacing: 2

            RowLayout {
                Layout.fillWidth: true
                spacing: 4

                CheckBox {
                    id: workBox

                    objectName: "area:work"
                    Layout.fillWidth: true
                    text: filter.sioul.text("area-filter-work")
                    checked: !!filter.shown && filter.shown.work === true
                    onToggled: {
                        filter.tick("work", workBox.checked)
                        workBox.checked = Qt.binding(() => !!filter.shown && filter.shown.work === true)
                    }
                }
                ToolButton {
                    objectName: "areaFilterHelp"
                    visible: filter.help !== ""
                    text: "?"
                    checkable: true
                    checked: list.helpShown
                    Accessible.name: filter.sioul.text("area-filter-how")
                    ToolTip.visible: hovered && !list.helpShown
                    ToolTip.text: filter.sioul.text("area-filter-how")
                    ToolTip.delay: 300
                    onClicked: list.helpShown = !list.helpShown
                }
            }
            CheckBox {
                id: adminBox

                objectName: "area:admin"
                Layout.fillWidth: true
                text: filter.sioul.text("area-filter-admin")
                checked: !!filter.shown && filter.shown.admin === true
                onToggled: {
                    filter.tick("admin", adminBox.checked)
                    adminBox.checked = Qt.binding(() => !!filter.shown && filter.shown.admin === true)
                }
            }
            CheckBox {
                id: leisureBox

                objectName: "area:leisure"
                Layout.fillWidth: true
                text: filter.sioul.text("area-filter-leisure")
                checked: !!filter.shown && filter.shown.leisure === true
                onToggled: {
                    filter.tick("leisure", leisureBox.checked)
                    leisureBox.checked = Qt.binding(() => !!filter.shown && filter.shown.leisure === true)
                }
            }
            // Every area, in one tap: a box, as every choice of a filter (the owner's rule of 22
            // December 2026, never a button), offered unticked while some area is not; ticked, the
            // three are, and it goes.
            CheckBox {
                id: everythingBox

                objectName: "areaFilterEverything"
                visible: filter.offersEverything && !!filter.shown && !(filter.shown.work === true && filter.shown.admin === true && filter.shown.leisure === true)
                Layout.fillWidth: true
                // The state it gives, by the name the box then says (one name, rule 20).
                text: filter.sioul.text("area-filter-all")
                checked: false
                onClicked: {
                    everythingBox.checked = false
                    filter.everything()
                }
            }
            // Your ticks hold: the hours' back, in one tick, offered while they hold.
            CheckBox {
                id: asHoursBox

                objectName: "areaFilterAsHours"
                visible: !!filter.shown && filter.shown.own === true
                Layout.fillWidth: true
                // A page's own words: plain text all the same.
                text: filter.theme.plain(filter.asHoursText)
                checked: false
                onClicked: {
                    asHoursBox.checked = false
                    filter.asHours()
                }
            }
            Label {
                objectName: "areaFilterHelpText"
                visible: list.helpShown
                Layout.fillWidth: true
                Layout.preferredWidth: 0
                Layout.topMargin: 4
                text: filter.helpText
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: filter.theme.muted
            }
        }
    }
}

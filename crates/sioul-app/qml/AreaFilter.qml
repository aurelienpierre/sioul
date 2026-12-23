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
// "All areas" (`offersEverything`) is a box ticked while the three are. The button is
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
        const now = { work: !!filter.shown && filter.shown.work === true, admin: !!filter.shown && filter.shown.admin === true, household: !!filter.shown && filter.shown.household === true, leisure: !!filter.shown && filter.shown.leisure === true }
        now[which] = on
        filter.ticked(["work", "admin", "household", "leisure"].filter(a => now[a]).join("+"))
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
            // « Ménage » (journeys-chores B2, M4): the fourth domain, before leisure.
            CheckBox {
                id: householdBox

                objectName: "area:household"
                Layout.fillWidth: true
                text: filter.sioul.text("area-filter-household")
                checked: !!filter.shown && filter.shown.household === true
                onToggled: {
                    filter.tick("household", householdBox.checked)
                    householdBox.checked = Qt.binding(() => !!filter.shown && filter.shown.household === true)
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
            // Every area: a state box, as FilterDrop's « Tout » (review 5, R5-9), ticked while the
            // three are. Ticked, the three are; unticked, none is.
            CheckBox {
                id: everythingBox

                readonly property bool all: !!filter.shown && filter.shown.work === true && filter.shown.admin === true && filter.shown.household === true && filter.shown.leisure === true

                objectName: "areaFilterEverything"
                visible: filter.offersEverything && !!filter.shown
                Layout.fillWidth: true
                // The state it gives, by the name the box then says (one name, rule 20).
                text: filter.sioul.text("area-filter-all")
                checked: everythingBox.all
                onToggled: {
                    if (everythingBox.checked)
                        filter.everything()
                    else
                        filter.ticked("")
                    everythingBox.checked = Qt.binding(() => everythingBox.all)
                }
            }
            // As the hours say: a state box, ticked while the hours (or a cell's own areas)
            // decide, greyed then since there is nothing to untick; live, unticked, while your
            // ticks hold: ticked, they are forgotten (review 5, R5-9).
            CheckBox {
                id: asHoursBox

                objectName: "areaFilterAsHours"
                visible: !!filter.shown
                enabled: !!filter.shown && filter.shown.own === true
                Layout.fillWidth: true
                // A page's own words: plain text all the same.
                text: filter.theme.plain(filter.asHoursText)
                checked: !!filter.shown && filter.shown.own !== true
                onToggled: {
                    if (asHoursBox.checked)
                        filter.asHours()
                    asHoursBox.checked = Qt.binding(() => !!filter.shown && filter.shown.own !== true)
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

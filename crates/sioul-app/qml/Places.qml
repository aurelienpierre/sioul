// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The places, on the left of the window (main.qml): New, then the places
// where your things live, then, apart at the bottom, closing the work day or
// the day (at any hour), the accounts, the rules (actions between your
// things, no thing of their own: the owner's word of 5 December 2026), the
// settings and one button that refreshes everything (its menu: e-mail fetched
// every minute); at its foot, level with the status line where that
// line is at the bottom, the button that shows their names or keeps their
// icons only (F9; on a computer, at the title bar's left end). One icon each
// (RailButton.qml), their names beside them when `named`; scrolled when the
// window is too short for them all. In a column too short to show three
// places above the foot (a phone held sideways), closing the work day or the
// day goes to the end of the scrolled places, so that the places keep room
// and the one shown is seen whole, never half under New. Made the first time
// they show: a phone's drawer is not made before ☰ is pressed.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic

Item {
    id: column

    required property var window
    // The key of a command (Commands.qml), as the person set it; the usual one in a stand-in.
    function keyOf(id, usual) {
        return column.window.commands ? column.window.commands.keyOf(id) : usual
    }
    required property var theme
    required property var sioul
    // Names beside the icons: in a phone's drawer, else as Settings ▸ Display says.
    required property bool named
    // A row: a finger's in a narrow window or on a touch screen (`theme.touch`), a pointer's elsewhere.
    readonly property int row: column.window.compact || column.theme.touch === true ? 44 : 36
    // The buttons' margin on each side.
    readonly property int inset: column.named ? 8 : 6
    // Too short to show three places above a foot that holds closing the day too (a phone
    // held sideways, 800 × 360): those two buttons then end the scrolled places. Counted from
    // what does not move with them (New, the foot's bar of icons, its strip), never from the
    // list's own height, which they change.
    readonly property bool cramped: column.height - (strip.visible ? strip.height : 0) - 8 - (1 + 8 + footGrid.height + 8 + 2 * column.row + 2) - 10 - (newButton.y + newButton.height + 10) < 3 * column.row + 4
    // What the window reaches: New (its menu comes under it), the button that
    // shows the names or keeps the icons (the keyboard's focus stays on it), the places.
    readonly property alias addButton: newButton
    readonly property alias namesButton: namesToggle
    readonly property alias list: placesList
    readonly property alias repeater: placesRepeater

    // The places in the menu's order, those of this device.
    PlaceOrder {
        id: placeOrder

        telephony: column.sioul.telephony === true
        features: column.sioul.features || ""
    }

    // The place shown, brought into view in the list: as the list is made, as the drawer opens on a
    // phone, or as the page changes, so that a place far down the list (Rules, the last) is seen chosen.
    function revealCurrent() {
        for (let i = 0; i < placesRepeater.count; i++) {
            const button = placesRepeater.itemAt(i) as RailButton
            if (button && button.current)
                placesList.reveal(button)
        }
    }
    // Made as a phone's drawer first opens, after the page was chosen: the place shown in view then too.
    Component.onCompleted: Qt.callLater(column.revealCurrent)
    Connections {
        target: column.window

        function onPlacesOpenChanged() {
            if (column.window.placesOpen)
                Qt.callLater(column.revealCurrent)
        }
        function onPageChanged() {
            Qt.callLater(column.revealCurrent)
        }
    }

    // Something new, of any kind: always here, whatever the page.
    RailButton {
        id: newButton

        x: column.inset
        y: 8
        width: column.width - 2 * column.inset
        height: column.row
        theme: column.theme
        iconName: "list-add"
        name: column.sioul.text("ui-new")
        keys: column.keyOf("new", "Ctrl+N")
        after: "  ▾"
        named: column.named
        filled: true
        sayTip: column.window.sayRailTip
        onChosen: column.window.showNewMenu()
    }

    // Where your things live; scrolled when the window is too short for them all.
    Flickable {
        id: placesList

        // A button reached by Tab, brought into view.
        function reveal(item) {
            if (item.y < placesList.contentY)
                placesList.contentY = item.y
            else if (item.y + item.height > placesList.contentY + placesList.height)
                placesList.contentY = item.y + item.height - placesList.height
        }

        y: newButton.y + newButton.height + 10
        width: column.width
        height: Math.max(0, Math.min(placesList.contentHeight, foot.y - 10 - placesList.y))
        contentHeight: placesColumn.height
        flickableDirection: Flickable.VerticalFlick
        boundsBehavior: Flickable.StopAtBounds
        interactive: placesList.contentHeight > placesList.height + 1
        clip: placesList.interactive
        // More of them than the window shows: a thin bar says so.
        ScrollBar.vertical: ScrollBar {
            interactive: false
            policy: placesList.interactive ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff
        }

        Column {
            id: placesColumn

            x: column.inset
            width: column.width - 2 * column.inset
            spacing: 2

            Repeater {
                id: placesRepeater

                // In the menu's order (PlaceOrder.qml), which the keys Ctrl+1
                // to Ctrl+9 follow: Porch, Health, Projects, Mail, Texts…;
                // Texts on a computer (TextsPage.qml, which says how to turn
                // texts on when they are not read here yet), a phone having
                // its own SMS app; Bookmarks on a phone once its files are sealed
                // (backend.rs, `hide_what_has_no_page`).
                model: placeOrder.shown

                delegate: RailButton {
                    id: placeButton

                    required property var modelData
                    required property int index

                    width: placesColumn.width
                    height: column.row
                    theme: column.theme
                    iconName: placeButton.modelData.iconName
                    name: placeOrder.said(placeButton.modelData.name, column.sioul)
                    // The first nine places' keys, by their place in the menu.
                    keys: placeOrder.keyAt(placeButton.index)
                    named: column.named
                    place: true
                    current: column.window.page === placeButton.modelData.page
                    sayTip: column.window.sayRailTip
                    onChosen: {
                        column.window.page = placeButton.modelData.page
                        column.window.placesOpen = false
                    }
                    onActiveFocusChanged: {
                        if (placeButton.activeFocus)
                            placesList.reveal(placeButton)
                    }

                    // A voice memo still recording while another page shows (NotesPage.qml):
                    // a warm dot on the Notes line, on every page.
                    Rectangle {
                        objectName: "memoDot"
                        visible: placeButton.modelData.page === 6 && column.window.memoRecording === true
                        width: 8
                        height: 8
                        radius: 4
                        color: column.theme.warm
                        anchors.right: parent.right
                        anchors.rightMargin: column.named ? 10 : 4
                        anchors.top: column.named ? undefined : parent.top
                        anchors.topMargin: 4
                        anchors.verticalCenter: column.named ? parent.verticalCenter : undefined
                    }
                }
            }
            // In a short column, closing the work day and the day end the places, after a line.
            Loader {
                objectName: "closingInList"
                width: placesColumn.width
                active: column.cramped
                visible: column.cramped
                sourceComponent: closing
            }
        }
    }

    // The work day, and the whole day, closed at any hour (docs/reviews.md):
    // each review asks how it went, all of it optional; the status line
    // offers each only at its time. Each tip says, on a line of its own,
    // what closing does. In the foot, or at the end of the places in a
    // short column (`cramped`), after a line there.
    Component {
        id: closing

        Column {
            id: closingColumn

            spacing: 2

            Rectangle {
                visible: column.cramped
                width: closingColumn.width
                height: 1
                color: column.theme.line
            }
            Item {
                visible: column.cramped
                width: 1
                height: 6
            }
            Repeater {
                model: [{ kind: "work", iconName: "task-complete" }, { kind: "night", iconName: "system-suspend" }]

                delegate: RailButton {
                    id: closeButton

                    required property var modelData

                    width: closingColumn.width
                    height: column.row
                    theme: column.theme
                    iconName: closeButton.modelData.iconName
                    name: column.sioul.text("review-close-" + closeButton.modelData.kind)
                    tip: closeButton.name + "\n" + column.sioul.text("review-close-" + closeButton.modelData.kind + "-tip")
                    named: column.named
                    sayTip: column.window.sayRailTip
                    onChosen: {
                        column.window.placesOpen = false
                        column.window.reviewDay(closeButton.modelData.kind)
                    }
                }
            }
        }
    }

    // Apart: closing the work day, and the whole day, named where the places'
    // names show; then Sioul itself, the accounts, the settings and everything
    // fetched again, their icons alone, on one row where the column is wide
    // enough (with names, a phone's drawer), else one under the other.
    Column {
        id: foot

        x: column.inset
        width: column.width - 2 * column.inset
        anchors.bottom: parent.bottom
        anchors.bottomMargin: (strip.visible ? strip.height : 0) + 8
        spacing: 8

        Rectangle {
            width: foot.width
            height: 1
            color: column.theme.line
        }
        // Closing the day, here unless the column is short (then at the end of the places).
        Loader {
            objectName: "closingInFoot"
            width: foot.width
            active: !column.cramped
            visible: !column.cramped
            sourceComponent: closing
        }
        Grid {
            id: footGrid

            // Four icons side by side where they fit; else stacked (the icons' column).
            readonly property bool row: foot.width >= 4 * 44 + 3 * 4

            objectName: "placesFoot"
            anchors.horizontalCenter: parent.horizontalCenter
            columns: footGrid.row ? 4 : 1
            spacing: footGrid.row ? 4 : 2

            Repeater {
                model: [{ page: 11, name: "ui-accounts", iconName: "user-identity" }, { page: 19, name: "ui-rules", iconName: "run-build" }, { page: 12, name: "ui-parameters", iconName: "settings-configure", keys: "Ctrl+0" }]

                delegate: RailButton {
                    id: sioulButton

                    required property var modelData

                    width: footGrid.row ? 44 : foot.width
                    height: column.row
                    theme: column.theme
                    iconName: sioulButton.modelData.iconName
                    name: column.sioul.text(sioulButton.modelData.name)
                    keys: sioulButton.modelData.keys || ""
                    place: true
                    current: column.window.page === sioulButton.modelData.page
                    sayTip: column.window.sayRailTip
                    onChosen: {
                        column.window.page = sioulButton.modelData.page
                        column.window.placesOpen = false
                    }

                    // An account needs you (main.qml's `accountTrouble`): a warm dot on Accounts,
                    // whose card says what; never a band over the page. Its words said to a
                    // screen reader before the button's keys (review 45, R45-9).
                    Accessible.description: [sioulButton.modelData.page === 11 ? (column.window.accountTroubleSaid || "") : "", sioulButton.keys].filter(words => words !== "").join(" ")

                    Rectangle {
                        objectName: "accountsDot"
                        visible: sioulButton.modelData.page === 11 && column.window.accountTrouble === true
                        width: 8
                        height: 8
                        radius: 4
                        color: column.theme.warm
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.margins: 4
                    }
                }
            }
            // Everything of every server asked again at once, turning until all have answered (refresh.rs).
            RailButton {
                id: refreshButton

                width: footGrid.row ? 44 : foot.width
                height: column.row
                theme: column.theme
                iconName: "view-refresh"
                name: column.sioul.text("ui-refresh-short")
                keys: column.keyOf("refresh", "F5")
                // The last fetch ("Mail fetched at 10:14.") on its own line: a past event, which the
                // status line no longer says (the redesign of « now », docs/design.md).
                tip: column.sioul.busy ? column.sioul.text("ui-refreshing") : column.sioul.text("ui-refresh-all") + (refreshButton.keys !== "" ? " (" + refreshButton.keys + ")" : "") + ((column.sioul.synced || "") !== "" ? "\n" + column.sioul.synced : "")
                enabled: !column.sioul.busy
                sayTip: column.window.sayRailTip
                onChosen: column.sioul.syncNow()
                // « Relever les courriels chaque minute »: how often, beside the button that fetches.
                hasMenu: true
                readonly property alias contextMenu: refreshMenu
                onMenuAsked: {
                    refreshButton.showTip(false, 0)
                    refreshMenu.popup()
                }

                SioulMenu {
                    id: refreshMenu

                    objectName: "refreshMenu"

                    MenuItem {
                        objectName: "mail-every-minute"
                        text: column.sioul.text("reach-card-mail")
                        checkable: true
                        checked: column.sioul.realtime === true
                        Accessible.description: column.theme.plain(column.sioul.text("ui-realtime-help"))
                        ToolTip.visible: hovered
                        ToolTip.text: column.theme.plain(column.sioul.text("ui-realtime-help"))
                        ToolTip.delay: 600
                        onTriggered: {
                            const on = column.sioul.realtime !== true
                            column.sioul.setRealtimeMode(on)
                            checked = Qt.binding(() => column.sioul.realtime === true)
                        }
                    }
                }
            }
        }
    }
    // Turning slowly while it fetches, and only where it can be seen: an
    // animation running in a hidden window still ticks sixty times a second.
    RotationAnimator {
        target: refreshButton.glyph
        running: column.sioul.busy && refreshButton.visible && column.window.visible
        from: 0
        to: 360
        duration: 1600
        loops: Animation.Infinite
        onRunningChanged: if (!running) refreshButton.glyph.rotation = 0
    }

    // Its foot, level with the status line and under its line, where that line
    // is at the bottom (a tablet): the button that shows the places' names
    // beside their icons, or keeps the icons only (F9). On a computer, that
    // button is at the title bar's left end, above the places (TitleBar.qml).
    Item {
        id: strip

        visible: !column.window.compact && !column.window.ownTitleBar
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: 36

        Rectangle {
            width: parent.width
            height: 1
            color: column.theme.line
        }
        RailButton {
            id: namesToggle

            x: column.inset
            anchors.verticalCenter: parent.verticalCenter
            width: strip.width - 2 * column.inset
            height: 28
            theme: column.theme
            iconName: column.named ? "sidebar-collapse-left" : "sidebar-expand-left"
            name: column.sioul.text(column.named ? "ui-places-names-hide" : "ui-places-names-show")
            keys: column.keyOf("names", "F9")
            named: column.named
            sayTip: column.window.sayRailTip
            onChosen: column.window.togglePlaces(namesToggle.visualFocus)
        }
    }
}

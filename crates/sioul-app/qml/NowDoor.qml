// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The bar's one door (the redesign of « now », candidate A; docs/design.md,
// "The status line"): what now is for, until when, and the meal, nap or night
// that follows where this time ends (« Travail jusqu'à 12:30, puis déjeuner »);
// then what reaches you, only when it is not As usual (« Ne pas déranger
// jusqu'à 11:00 »). Never cut: the sentence beside it gives way first. On a
// phone, the time alone in words, the reach state as its bell. A click, a
// tap, Enter, Space or Down opens the card « Maintenant » (NowCard.qml), and
// Escape there gives the focus back here (the menu button pattern); a right
// click or a long press, a short menu: Reachable for an hour, Do not disturb
// for an hour, As usual. Its name for screen readers starts with what it
// shows (WCAG 2.5.3). No letter key anywhere.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

LineButton {
    id: door

    required property var sioul
    // The window (main.qml): its moment, and what the card's rows open.
    required property var window
    // At the window's top (a computer's title bar): the card opens under it.
    property bool below: false
    // The status line it sits in: the card never covers it.
    property Item bar: null
    readonly property var moment: door.window && door.window.moment ? door.window.moment : ({})
    readonly property var now: door.moment.now || ({ short: "", then: "", kind: "any" })
    readonly property var dnd: door.moment.dnd || ({ on: false, state: "usual", reachable: null, paused: false })
    // What reaches you in a few words; "" while As usual.
    readonly property string reach: door.moment.dnd_short || ""
    // What now is for: with the need that follows where there is room, its few words on a phone.
    // A meal or a nap at its time, a block with no room left, the night said (health in the plan):
    // its few words in the bar's place, « Déjeuner : c'est l'heure », the icon in the accent colour.
    readonly property var need: door.moment.need || ({})
    readonly property bool needCalls: door.need.state === "time" || door.need.state === "no-room"
    readonly property bool needSaid: door.needCalls || (door.need.kind === "sleep" && door.need.state === "going-on")
    readonly property string timeWords: door.needSaid && (door.need.line || "") !== "" ? door.need.line : door.compact ? (door.now.short || "") : (door.now.then || door.now.short || "")
    // The time's icon, by its kind.
    readonly property var kindIcons: ({ work: "chronometer", admin: "x-office-document", household: "go-home", leisure: "love", "time-off": "transport-mode-flight", meal: "food", nap: "system-suspend", night: "system-suspend", "for-you": "emblem-favorite", free: "flower-shape", hold: "sioul-too-much", any: "clock" })
    readonly property string kindIcon: door.kindIcons[door.now.kind] || "clock"
    // The reach state's bell, as the card's states say it.
    readonly property string bellIcon: door.dnd.on === true ? "notification-disabled" : door.dnd.state === "reachable" ? "notification-active" : "notification-inactive"
    // The card, once made (tests, the documentation's pictures).
    readonly property alias cardLoader: cardLoader
    readonly property alias menuLoader: menuLoader

    // Asked for the sounds from the card (a phone's « Sons… »).
    signal soundsAsked

    function openCard() {
        cardLoader.active = true
        const card = cardLoader.item as NowCard
        card.open()
    }

    function openMenu() {
        menuLoader.active = true
        const menu = menuLoader.item as SioulMenu
        menu.popup()
    }

    // As usual: do-not-disturb off, or Reachable ended.
    function usual() {
        if (door.dnd.on === true)
            door.sioul.dndToggle(false, 0)
        else if (door.dnd.state === "reachable")
            door.sioul.reachChoose("usual", "")
    }

    objectName: "nowDoor"
    // Whole, always: what is beside it gives way first.
    Layout.minimumWidth: door.implicitWidth
    text: door.reach !== "" && !door.compact ? door.timeWords + " · " + door.reach : door.timeWords
    textColor: door.theme.text
    icon.name: door.kindIcon
    // Its words on a phone too: the line's one sentence.
    display: AbstractButton.TextBesideIcon
    tipOnHold: false
    name: door.theme.plain(door.reach !== "" ? door.timeWords + ", " + door.reach : door.timeWords)
    tip: door.sioul.text("now-door-help")
    Accessible.role: Accessible.ButtonMenu
    menuOpen: (cardLoader.item !== null && (cardLoader.item as Popup).opened) || (menuLoader.item !== null && (menuLoader.item as SioulMenu).opened)
    onChosen: door.openCard()
    Keys.onDownPressed: door.openCard()

    contentItem: Row {
        spacing: 6

        Icon {
            anchors.verticalCenter: parent.verticalCenter
            width: 16
            height: 16
            iconName: door.icon.name
            color: door.needCalls ? door.theme.accent : door.theme.muted
            size: 16
        }
        Label {
            id: words

            anchors.verticalCenter: parent.verticalCenter
            text: door.text
            textFormat: Text.PlainText
            font: door.font
            color: door.textColor
        }
        // A phone: the reach state as its bell, beside the words.
        Icon {
            visible: door.compact && door.reach !== ""
            anchors.verticalCenter: parent.verticalCenter
            width: 16
            height: 16
            iconName: door.bellIcon
            color: door.theme.accent
            size: 16
        }
        Caret {
            anchors.verticalCenter: parent.verticalCenter
            text: "▾"
            font: door.font
            color: door.theme.muted
        }
    }

    TapHandler {
        acceptedButtons: Qt.RightButton
        // A touch has no buttons: on a touch screen, the long press below.
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onTapped: door.openMenu()
    }
    TapHandler {
        id: hold

        acceptedDevices: PointerDevice.TouchScreen
        onLongPressed: {
            // Letting go then changes nothing.
            door.held = true
            const window = door.Window.window
            if (window)
                window.menuAt = hold.point.scenePosition
            door.openMenu()
        }
    }

    // Made the first time it opens.
    Loader {
        id: cardLoader

        active: false
        sourceComponent: NowCard {
            sioul: door.sioul
            theme: door.theme
            anchor: door
            below: door.below
            window: door.window
            compact: door.compact
            edgeItem: door.bar
            onSoundsAsked: door.soundsAsked()
        }
    }
    Loader {
        id: menuLoader

        active: false
        sourceComponent: SioulMenu {
            MenuItem {
                objectName: "menu-reachable"
                visible: door.dnd.paused !== true && door.dnd.state !== "reachable"
                height: visible ? implicitHeight : 0
                text: door.dnd.reach_capped !== undefined && door.dnd.reach_capped[1] === true ? door.theme.plain(door.sioul.textWith("reach-for-60-latest", "time", door.dnd.reach_tonight_time || "")) : door.sioul.text("reach-for-60")
                onTriggered: door.sioul.reachChoose("reachable", "60")
            }
            MenuItem {
                objectName: "menu-dnd"
                text: door.sioul.text("reach-menu-dnd")
                onTriggered: door.sioul.dndToggle(true, 60)
            }
            MenuItem {
                objectName: "menu-usual"
                visible: door.dnd.on === true || door.dnd.state === "reachable"
                height: visible ? implicitHeight : 0
                text: door.sioul.text("reach-usual")
                onTriggered: door.usual()
            }
        }
    }
}

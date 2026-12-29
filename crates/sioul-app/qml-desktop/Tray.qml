// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Sioul in the system tray, on a desktop (main.qml): a click shows the window
// or hides it, Sioul going on behind it (reminders, medicines, mail at its
// hours, the sharing); its menu shows or hides the window, closes the work
// day or the whole day on its sheet in the window (docs/reviews.md), sets
// Reachable for an hour, As usual or Do not disturb for an hour, lets
// everything through for a quarter of an hour or until stopped, or quits. On macOS it is in the menu bar. On Windows the end of work's notice
// and the night's come as its messages, and a click on one opens what it
// offers (main.qml's `onTrayNotice`). Without
// a tray (`available` false: GNOME without its extension, a bare window
// manager), closing the window quits, as before. Plasma's tray menu is made of
// widgets: on a computer Sioul is a widgets application (cpp/application.cpp),
// and this is loaded once the window shows (main.qml's loadTray). Kept out of
// qml/: the phone's build reads that folder for the modules to carry, and this
// one would bring Qt Widgets along for a tray Android has not (build.rs).

import QtQuick
import Qt.labs.platform as Platform

Platform.SystemTrayIcon {
    id: tray

    required property var window
    required property var sioul

    visible: true
    // Sioul's own icon (app.qrc), as on its windows.
    icon.source: "qrc:/sioul/icon/64.png"
    tooltip: "Sioul"
    menu: Platform.Menu {
        // Never shown by itself: the tray shows it at a right click. A menu
        // "visible", as Qt.labs.platform has it by default, is a menu on the
        // screen: Plasma's tray menu (plasma-integration's SystemTrayMenu) and
        // the widgets' (QWidgetPlatformMenu) pass it to their QMenu, which
        // then opened at the screen's top left corner (0, 0), unasked, once
        // Sioul started, until a click elsewhere (seen 7 October 2026).
        visible: false

        Platform.MenuItem {
            text: tray.window.visible ? tray.sioul.text("tray-hide") : tray.sioul.text("tray-show")
            onTriggered: tray.window.toggleShown()
        }
        Platform.MenuSeparator {}
        // The three states (part 5 of "What reaches you"), the one now ticked:
        // Reachable for an hour (never during a pause), As usual, Do not disturb for an hour.
        Platform.MenuItem {
            objectName: "trayReachable"
            readonly property var dnd: tray.window.moment && tray.window.moment.dnd ? tray.window.moment.dnd : ({})

            visible: dnd.paused !== true
            checkable: true
            checked: dnd.on !== true && dnd.state === "reachable" && !dnd.through
            text: tray.sioul.text("reach-for-60")
            onTriggered: tray.sioul.reachChoose("reachable", "60")
        }
        Platform.MenuItem {
            objectName: "trayUsual"
            readonly property var dnd: tray.window.moment && tray.window.moment.dnd ? tray.window.moment.dnd : ({})

            checkable: true
            checked: dnd.on !== true && dnd.state !== "reachable"
            text: tray.sioul.text("reach-usual")
            onTriggered: {
                if (dnd.on === true)
                    tray.sioul.dndToggle(false, 0)
                else if (dnd.state === "reachable")
                    tray.sioul.reachChoose("usual", "")
            }
        }
        Platform.MenuItem {
            objectName: "trayDnd"
            readonly property var dnd: tray.window.moment && tray.window.moment.dnd ? tray.window.moment.dnd : ({})

            checkable: true
            checked: dnd.on === true
            text: tray.sioul.text("reach-menu-dnd")
            onTriggered: tray.sioul.dndToggle(true, 60)
        }
        Platform.MenuSeparator {}
        // "Let everything through" (docs/do-not-disturb.md): a quarter of an hour, or until
        // you stop it, on every device; while on, Stop.
        Platform.MenuItem {
            objectName: "trayThroughQuarter"
            readonly property var dnd: tray.window.moment && tray.window.moment.dnd ? tray.window.moment.dnd : ({})

            visible: !dnd.through
            text: tray.sioul.text("through-quarter")
            onTriggered: tray.sioul.letEverythingThrough(true, 15)
        }
        Platform.MenuItem {
            objectName: "trayThroughOpen"
            readonly property var dnd: tray.window.moment && tray.window.moment.dnd ? tray.window.moment.dnd : ({})

            visible: !dnd.through
            text: tray.sioul.text("through-open")
            onTriggered: tray.sioul.letEverythingThrough(true, 0)
        }
        Platform.MenuItem {
            objectName: "trayThroughStop"
            readonly property var dnd: tray.window.moment && tray.window.moment.dnd ? tray.window.moment.dnd : ({})

            visible: !!dnd.through
            text: tray.sioul.text("through-stop")
            onTriggered: tray.sioul.letEverythingThrough(false, 0)
        }
        Platform.MenuSeparator {}
        // At any hour, as the places' two buttons: each on its sheet, the window brought back.
        Platform.MenuItem {
            objectName: "closeWorkDay"
            text: tray.sioul.text("review-close-work")
            onTriggered: tray.window.reviewFromTray("work")
        }
        Platform.MenuItem {
            objectName: "closeWholeDay"
            text: tray.sioul.text("review-close-night")
            onTriggered: tray.window.reviewFromTray("night")
        }
        // "I'm eating now" (docs/health.md), as the status line's button: the nearest meal
        // starts now; while one goes on, "I've finished".
        Platform.MenuItem {
            objectName: "trayMealNow"
            readonly property var meal: tray.window.moment && tray.window.moment.meal ? tray.window.moment.meal : ({})
            // The moment's first statement, as the card « Now »'s first row (health in the plan):
            // « Je me lève » while the night said goes on, « Je fais la sieste » at a nap's time.
            readonly property var need: tray.window.moment && tray.window.moment.need ? tray.window.moment.need : ({})
            readonly property var first: (need.first || []).length > 0 ? need.first[0] : null

            visible: first !== null || meal.offered === true
            text: String(first !== null ? first.text : meal.eating === true ? tray.sioul.text("meal-done") : tray.sioul.text("meal-now") ?? "").replace(/</g, "<\u2060")
            onTriggered: {
                if (first !== null) {
                    tray.sioul.sayNeed(first.action, need.key || "")
                    return
                }
                const problem = meal.eating === true ? tray.sioul.doneEating() : tray.sioul.eatNow("")
                if (problem !== "")
                    tray.sioul.status = problem
            }
        }
        Platform.MenuSeparator {}
        // « C'est trop » (docs/pauses.md), as at the bar's end: everything held on every device,
        // the window brought back on its screen « Tout est en attente ». Apart, before Quit.
        Platform.MenuItem {
            objectName: "trayTooMuch"
            text: tray.sioul.text("too-much")
            onTriggered: {
                tray.sioul.pauseNow()
                if (!tray.window.visible)
                    tray.window.toggleShown()
            }
        }
        Platform.MenuSeparator {}
        Platform.MenuItem {
            text: tray.sioul.text("tray-quit")
            onTriggered: tray.window.quitSioul()
        }
    }
    // A click: hidden when it is in front, else shown and brought forward.
    onActivated: reason => {
        if (reason === Platform.SystemTrayIcon.Trigger)
            tray.window.toggleShown()
    }
    // One of its messages clicked: what the last notice offered (Windows),
    // else the window (main.qml's `trayMessageClicked`).
    onMessageClicked: tray.window.trayMessageClicked()
}

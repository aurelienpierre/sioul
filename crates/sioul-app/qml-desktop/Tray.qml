// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Sioul in the system tray, on a desktop (main.qml): a click shows the window
// or hides it, Sioul going on behind it (reminders, medicines, mail at its
// hours, the sharing); its menu shows or hides the window, closes the work
// day or the whole day on its sheet in the window (docs/reviews.md), says or
// ends Do not disturb (an hour) and Let everything through (a quarter of an
// hour), or quits. On macOS it is in the menu bar. On Windows the end of work's notice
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

    // What reaches you now (everywhere.rs's `moment`), and whether everything is on hold.
    readonly property var dnd: tray.window.moment && tray.window.moment.dnd ? tray.window.moment.dnd : ({})
    readonly property bool held: !!(tray.window.moment && tray.window.moment.now) && tray.window.moment.now.kind === "hold"

    // A line of the card « Maintenant »: its name and its end, or the word that ends it.
    function say(held, name, end): string {
        const said = tray.sioul.text(name)
        return held ? tray.sioul.textWith("now-stop-one", "name", said) : tray.sioul.textArgs("now-say-one", JSON.stringify({ name: said, end: tray.sioul.text(end) }))
    }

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
        // The two lines of the card « Maintenant » that close or open the door, with the same
        // ends; the one that holds is ended here, by its name. « C'est trop » holds everything:
        // neither is offered then.
        Platform.MenuItem {
            objectName: "trayDnd"
            readonly property bool held: tray.dnd.on === true && !tray.dnd.through

            visible: !tray.held
            text: tray.say(held, "dnd-switch", "reach-len-60")
            onTriggered: held ? tray.sioul.dndToggle(false, 0) : tray.sioul.dndToggle(true, 60)
        }
        Platform.MenuItem {
            objectName: "trayThrough"
            // « Joignable », which an older Sioul on another device may still say, is ended here too.
            readonly property bool reachable: tray.dnd.on !== true && tray.dnd.state === "reachable" && !tray.dnd.through
            readonly property bool held: !!tray.dnd.through || reachable

            visible: !tray.held
            text: tray.say(held, "through-say", "reach-len-15")
            onTriggered: {
                if (reachable)
                    tray.sioul.reachChoose("usual", "")
                else
                    tray.sioul.letEverythingThrough(!held, held ? 0 : 15)
            }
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

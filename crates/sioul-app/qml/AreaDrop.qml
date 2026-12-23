// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Domaine, in a full list's head (ViewHead.qml; docs/areas.md, "A full list
// never follows the hours"): the three areas as checkboxes, every one
// ticked as the list's usual state, at any hour; then « Selon vos heures »,
// unticked unless you tick it, which gives the choice back to the hours. Its
// name at rest, its value once you tick fewer (« Travail · Démarches »), «
// Selon vos heures » while it follows them. Rust keeps the ticks (`shown`,
// `areafilter::Shown`); « Selon vos heures » is the view's `hours`
// (`viewdisplay`).

import QtQuick

FilterDrop {
    id: drop

    // What Rust says shows ({work, admin, leisure, …}); null until it says.
    property var shown: null
    // « Selon vos heures » ticked for this view.
    property bool hours: false
    // The view whose « Selon vos heures » this keeps by itself (`viewdisplay`: "mail",
    // "projects", "budgets"); "" when the page keeps it.
    property string view: ""

    // The three areas now ticked, as written ("work+leisure").
    signal ticked(string areas)
    // « Selon vos heures » ticked or not.
    signal hoursTicked(bool on)
    // That choice written and read back (`view` set): the page reads its list again.
    signal hoursKept
    // A choice of « Selon vos heures » waiting for its write.
    property bool waiting: false

    kind: "areas"
    name: drop.sioul.text("view-filter-areas")
    multi: true
    options: [
        { id: "work", text: drop.sioul.text("area-filter-work") },
        { id: "admin", text: drop.sioul.text("area-filter-admin") },
        { id: "household", text: drop.sioul.text("area-filter-household") },
        { id: "leisure", text: drop.sioul.text("area-filter-leisure") }
    ]
    usual: ["work", "admin", "household", "leisure"]
    // The ticks as picked, until Rust's next word on them: a box flips at once, the list follows.
    property var held: null
    onShownChanged: drop.held = null
    chosen: drop.held !== null ? drop.held : drop.shown ? ["work", "admin", "household", "leisure"].filter(a => drop.shown[a] === true) : ["work", "admin", "household", "leisure"]
    extras: [{ id: "hours", text: drop.sioul.text("area-filter-as-hours"), checked: drop.hours }]
    extraShown: drop.hours ? drop.sioul.text("area-filter-as-hours") : ""
    onPicked: ids => {
        drop.held = ids
        drop.ticked(ids.join("+"))
    }
    onExtraToggled: (id, on) => {
        if (drop.view !== "") {
            const kept = JSON.parse(drop.sioul.viewDisplay(drop.view) || "{}")
            kept.hours = on
            drop.waiting = true
            drop.sioul.setViewDisplay(drop.view, JSON.stringify(kept))
            drop.hours = on
        }
        drop.hoursTicked(on)
    }

    // « Selon vos heures » as this device keeps it, read again when told (an agent may set it).
    function readHours() {
        if (drop.view !== "")
            drop.hours = JSON.parse(drop.sioul.viewDisplay(drop.view) || "{}").hours === true
    }

    Component.onCompleted: drop.readHours()

    Connections {
        target: drop.view !== "" && typeof drop.sioul.reloadViewDisplays === "function" ? drop.sioul : null
        ignoreUnknownSignals: true

        function onViewDisplaysChanged() {
            drop.readHours()
            if (drop.waiting) {
                drop.waiting = false
                drop.hoursKept()
            }
        }
    }
}

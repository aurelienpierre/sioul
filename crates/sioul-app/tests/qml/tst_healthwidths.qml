// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Health page and its parts on a small phone, 360 points, in French, with the words Sioul
// really shows (crates/sioul-core/locales/fr/sioul.ftl), in the window's font and in
// OpenDyslexic: nothing ends past the column, no tick box, switch nor button widens it. Made up.
// Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 360
    height: 2400

    FontLoader {
        source: "../../fonts/OpenDyslexic-Regular.otf"
    }

    Theme {
        id: phoneTheme

        compact: true
        touch: true
    }

    // The catalogue's simple messages: `key = value`, a value on the next indented line.
    readonly property var french: {
        const file = new XMLHttpRequest()
        file.open("GET", Qt.resolvedUrl("../../../sioul-core/locales/fr/sioul.ftl"), false)
        file.send()
        const words = {}
        let key = ""
        for (const line of file.responseText.split("\n")) {
            const said = /^([a-z0-9][a-z0-9-]*) = ?(.*)$/.exec(line)
            if (said) {
                key = said[1]
                words[key] = said[2]
            } else if (key !== "" && /^\s+[^.\s*[]/.test(line) && words[key] === "") {
                words[key] = line.trim()
            }
        }
        return words
    }

    readonly property var everyDay: [true, true, true, true, true, true, true]

    QtObject {
        id: mock

        property string healthView: ""
        property string status: ""
        property string features: ""
        property bool away: false
        signal sharedIn(var stores)
        signal modeChanged
        signal thingWritten(string token, string answer)
        signal gesturesSaved

        function text(key) { return root.french[key] === undefined ? key : root.french[key] }
        function textWith(key, name, value) { return mock.text(key).replace(new RegExp("\\{ *\\$" + name + " *\\}", "g"), value) }
        function textCounted(key, n) { return mock.text(key) }
        function textArgs(key, args) { return mock.text(key) }
        function showHealthWeek(day) {}
        function dayReviewLine(date) { return "null" }
        function needs() {
            const block = at => ({ name: "", at: at, minutes: 20, before: 10, after: 15, days: root.everyDay, on: true, notices: true })
            return JSON.stringify({
                needs: { meals_on: true, meals: [block("08:00")], naps_on: true, naps: [block("14:00")], sleep_on: true, sleep: { bed: "23:00", wake: "07:00", wind_down: 60, notices: true, alarm: root.everyDay }, heads_up: 15, later: 15 },
                usual: { meals: ["Petit déjeuner"], nap: "Sieste", sleep: "" },
                gaps: [],
                gestures: { list: [{ id: "t", name: "Dents", moment: "after-meal:0", before: 90, days: root.everyDay, notice: true, lacks: "" }], moments: [{ key: "after-meal:0", text: "Après : petit déjeuner" }] },
                wake: { phone: true, names: [], short: ["lun", "mar", "mer", "jeu", "ven", "sam", "dim"], next: "", exact: true, screen: true, notifications: true }
            })
        }
    }

    QtObject {
        id: shell

        property string today: "2096-10-02"
        property point menuAt: Qt.point(10, 10)
        property string page: "health"
    }

    Control {
        id: column

        width: 340
        height: root.height
    }

    Component {
        id: needsPart

        NeedsSection {
            width: 340
            sioul: mock
            theme: phoneTheme
        }
    }
    Component {
        id: medicinesPart

        MedicinesSection {
            width: 340
            sioul: mock
            theme: phoneTheme
            medicines: [{ id: "demo", name: "Demo", dose: "1 comprimé", when: "08:00", notes: [], schedule: { every: "day", times: ["08:00"] } }]
            prescriptions: [{ id: "p", title: "Ordonnance", prescriber: "", lines: [], next: [], covers: "", medicines: ["Demo"], paper_title: "Ordonnance de la consultation du mois d’octobre à l’hôpital", paper_file: "/home/personne/papier.pdf" }]
        }
    }
    Component {
        id: pagePart

        HealthPage {
            width: 360
            height: root.height
            sioul: mock
            theme: phoneTheme
            window: shell
        }
    }
    Component {
        id: formPart

        MedicineDialog {
            sioul: mock
            theme: phoneTheme
        }
    }

    TestCase {
        name: "HealthWidths"
        when: windowShown

        function walk(item, found) {
            if (!item || item.visible === false)
                return found
            found.push(item)
            for (const kid of item.children || [])
                walk(kid, found)
            return found
        }

        // What ends past `box`, in words.
        function past(box) {
            return walk(box, []).filter(item => item.width > 0 && item.height > 0 && item.mapToItem(box, item.width, 0).x > box.width + 1).map(item => String(item).split("(")[0] + " « " + String(item.text || item.objectName).slice(0, 40) + " » ends at " + Math.round(item.mapToItem(box, item.width, 0).x)).join("; ")
        }

        function test_nothing_past_a_small_phone_data() {
            const out = []
            for (const family of ["", "OpenDyslexic"])
                for (const part of ["needs", "medicines", "page", "form"])
                    out.push({ tag: part + " " + (family || "usual font"), part: part, family: family })
            return out
        }

        function test_nothing_past_a_small_phone(data) {
            column.font.family = data.family !== "" ? data.family : Qt.application.font.family
            const empty = { date: "2096-10-02", title: "Mardi", short: "mar.", today: true, past: false, editable: true, items: [] }
            mock.healthView = JSON.stringify({ any: false, unreadable: "", week: { monday: "2096-10-01", today: "2096-10-02", days: [empty] }, missed: [], shared_note: "", reminded_there: "", later: 15, medicines: [], prescriptions: [] })
            const made = createTemporaryObject({ needs: needsPart, medicines: medicinesPart, page: pagePart, form: formPart }[data.part], column)
            verify(made !== null)
            let box = made
            if (data.part === "form") {
                made.edit({ id: "demo", name: "Demo", dose: "", schedule: { every: "hours", hours: 8, from: 4000000000 } }, [], { meals: [] })
                tryVerify(() => made.opened)
                box = made.contentItem
            }
            waitForRendering(column)
            wait(50)
            compare(past(box), "")
            if (data.part === "page")
                verify(findChild(made, "healthNeedsSet").visible, "its longest button is shown")
            if (data.part === "form")
                made.close()
        }
    }
}

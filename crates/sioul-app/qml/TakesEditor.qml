// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A medicine's takes at set times each day, as rows (MedicineDialog.qml,
// PrescriptionDialog.qml): each its time, picked (TimeField.qml), and its own
// amount, only when it differs from the medicine's dose ("2 tablets" at
// 20:00, the dose "1 tablet" at the others); Add a take adds a row, each row
// can be taken out. The amounts and the times are read when the form saves
// (`takes()`): no take, two at one time, are said then (`health::apply_medicine`).
//
// When the form gives the settings' meals (`meals`), each take has one more
// choice: at a set time, or before, with or after a meal; then the meal, and
// for before and after the minutes. A take tied keeps its time: where the
// tie puts it on a usual day, filled when the tie is chosen, said « sinon à »
// (what an older Sioul reminds at, and the day's fallback), and still changed
// by hand. Sioul advises nothing: the words are a leaflet's, copied. Two
// takes tied the same way to one meal are refused (`refused`); a tie to a
// meal gone from the settings is said, to tie again or untie; a tie whose
// take is gone (`lost`) is said and leaves at the next save. Without `meals`
// the rows are as they were, and `takes()` gives {time, amount} alone.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: editor

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The medicine's dose, what a take with no amount of its own is given: its field's hint.
    property string usual: ""

    // The settings' meals a take can be tied to, [{id, name, at, end}] (`at`, `end`: its usual
    // start and end, "12:30"); null when the form does not say: no tie offered.
    property var meals: null
    readonly property var whens: ["", "before", "with", "after"]
    // A take is tied here, to a meal there or gone: the choice shows even with no meal left.
    property bool anyTied: false
    readonly property bool tying: editor.meals !== null && (editor.meals.length > 0 || editor.anyTied)
    // Two takes tied the same way to one meal: said, and the form does not save. "" none.
    property string refused: ""
    // The ties whose take is no longer there (their times, "07:30"), as the form was given them.
    property var lost: []
    // A phone's form: no room for « sinon à » beside the time.
    readonly property bool narrow: editor.width < 400

    // A take changed, added or taken out by hand (not when `load` fills the rows).
    signal edited

    // The takes now, [{time, amount}], in the rows' order; with its tie, {meal, when, minutes}
    // (`meal` "" for none), when ties are offered or the take came with one.
    function takes() {
        const out = []
        for (let i = 0; i < rows.count; i++) {
            const row = rows.get(i)
            const take = { time: row.time, amount: row.amount }
            if (editor.meals !== null || row.meal !== "") {
                take.meal = row.meal
                take.when = row.meal !== "" ? row.tie : ""
                take.minutes = row.meal !== "" && row.tie !== "with" ? row.minutes : 0
            }
            out.push(take)
        }
        return out
    }

    // Rows for `takes` ([{time, amount}], each with its tie when it has one); one at 08:00
    // when there are none. `lost`: the ties whose take is gone.
    function load(takes, lost) {
        rows.clear()
        for (const take of (takes && takes.length > 0 ? takes : [{ time: "08:00", amount: "" }])) {
            const tied = (take.meal || "") !== "" && editor.whens.indexOf(take.when || "") > 0
            rows.append({ time: take.time, amount: take.amount || "", meal: tied ? String(take.meal) : "", tie: tied ? take.when : "", minutes: tied ? Number(take.minutes) || 0 : 0 })
        }
        editor.lost = lost || []
        editor.check()
    }

    // A new take at a usual time not taken yet: morning, evening, noon, then the hours between.
    function add() {
        const taken = editor.takes().map(t => t.time)
        const usual = ["08:00", "20:00", "12:00", "18:00", "22:00", "06:00", "10:00", "14:00", "16:00"]
        rows.append({ time: usual.find(t => taken.indexOf(t) < 0) || "12:00", amount: "", meal: "", tie: "", minutes: 0 })
        editor.edited()
    }

    function mealOf(id) {
        return (editor.meals || []).find(m => String(m.id) === id) || null
    }

    // Where a tie puts its take on a usual day ("12:00" for 30 minutes before a lunch at 12:30);
    // "" when the meal's times are not known.
    function usualTime(meal, tie, minutes) {
        const m = editor.mealOf(meal)
        const read = words => {
            const parts = /^(\d{1,2}):(\d{2})$/.exec(words || "")
            return parts ? Number(parts[1]) * 60 + Number(parts[2]) : -1
        }
        const base = m === null ? -1 : tie === "after" ? (read(m.end) >= 0 ? read(m.end) : read(m.at)) : read(m.at)
        if (base < 0)
            return ""
        const at = (((base + (tie === "before" ? -minutes : tie === "after" ? minutes : 0)) % 1440) + 1440) % 1440
        const pad = n => n < 10 ? "0" + n : String(n)
        return pad(Math.floor(at / 60)) + ":" + pad(at % 60)
    }

    // A take's tie chosen by hand: the way ("" at a set time), the meal, the minutes. Its time
    // follows, to where that puts it on a usual day; untied, its time stays as it is.
    function tie(index, way, meal, minutes) {
        const tied = way !== ""
        rows.setProperty(index, "tie", way)
        rows.setProperty(index, "meal", tied ? meal : "")
        rows.setProperty(index, "minutes", tied && way !== "with" ? minutes : 0)
        const usual = tied ? editor.usualTime(meal, way, way === "with" ? 0 : minutes) : ""
        if (usual !== "")
            rows.setProperty(index, "time", usual)
        editor.check()
        editor.edited()
    }

    // Whether a take is tied, and whether two are tied the same way to one meal.
    function check() {
        const seen = {}
        let tied = false
        let refused = ""
        for (let i = 0; i < rows.count; i++) {
            const row = rows.get(i)
            if (row.meal === "")
                continue
            tied = true
            const key = row.meal + " " + row.tie
            if (seen[key] && refused === "") {
                const meal = editor.mealOf(row.meal)
                refused = editor.sioul.textWith("take-meal-twice", "meal", meal ? meal.name : row.meal)
            }
            seen[key] = true
        }
        editor.anyTied = tied
        editor.refused = refused
    }

    spacing: 4

    ListModel {
        id: rows
    }

    Repeater {
        model: rows

        delegate: ColumnLayout {
            id: row

            required property int index
            required property string time
            required property string amount
            required property string meal
            required property string tie
            required property int minutes
            readonly property bool tied: row.meal !== ""
            // Tied to a meal that is no longer in the settings: said, to tie again or untie.
            readonly property bool gone: row.tied && editor.mealOf(row.meal) === null

            Layout.fillWidth: true
            spacing: 2

            // Tied: its time is the fallback, where an older Sioul reminds. Said before the
            // time; above it where the row has no room (a phone's form).
            Label {
                objectName: "takeElseAbove"
                visible: row.tied && editor.narrow
                Layout.fillWidth: true
                text: editor.sioul.text("take-meal-else")
                font.pixelSize: 13
                color: editor.theme.muted
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                Label {
                    objectName: "takeElse"
                    visible: row.tied && !editor.narrow
                    text: editor.sioul.text("take-meal-else")
                    color: editor.theme.muted
                }
                TimeField {
                    id: picked

                    sioul: editor.sioul
                    theme: editor.theme
                    time: row.time
                    onEdited: {
                        rows.setProperty(row.index, "time", picked.time)
                        editor.edited()
                    }
                }
                TextField {
                    id: own

                    // What is left of the row: never widening the form on a phone.
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    Layout.minimumWidth: 60
                    text: row.amount
                    placeholderText: editor.theme.plain(editor.usual !== "" ? editor.usual : editor.sioul.text("health-take-amount-hint"))
                    Accessible.name: editor.sioul.text("health-take-amount-hint")
                    onTextEdited: {
                        rows.setProperty(row.index, "amount", own.text)
                        editor.edited()
                    }
                }
                RemoveButton {
                    what: editor.sioul.text("health-take-remove")
                    onClicked: {
                        rows.remove(row.index)
                        editor.check()
                        editor.edited()
                    }
                }
            }
            // At a set time, or before, with or after a meal; then which meal, and the minutes.
            Flow {
                objectName: "takeTie"
                visible: editor.tying
                Layout.fillWidth: true
                Layout.bottomMargin: 4
                spacing: 6

                PlainComboBox {
                    objectName: "takeWhen"
                    width: Math.min(implicitWidth, parent.width)
                    model: [editor.sioul.text("take-meal-none"), editor.sioul.text("take-meal-before"), editor.sioul.text("take-meal-with"), editor.sioul.text("take-meal-after")]
                    currentIndex: Math.max(0, editor.whens.indexOf(row.tie))
                    Accessible.name: editor.sioul.text("health-field-when")
                    onActivated: index => {
                        const way = editor.whens[index]
                        // The meal it had, else the first; a leaflet's usual 30 minutes before, none after.
                        const meal = row.tied && !row.gone ? row.meal : editor.meals.length > 0 ? String(editor.meals[0].id) : ""
                        if (way !== "" && meal === "")
                            editor.tie(row.index, way, row.meal, way === "before" ? 30 : 0)
                        else
                            editor.tie(row.index, way, meal, way === row.tie ? row.minutes : way === "before" ? 30 : 0)
                    }
                }
                PlainComboBox {
                    objectName: "takeMeal"
                    visible: row.tied && editor.meals !== null && editor.meals.length > 0
                    width: Math.min(implicitWidth, parent.width)
                    model: (editor.meals || []).map(m => editor.theme.plain(m.name))
                    // A meal gone: none shown as chosen.
                    currentIndex: (editor.meals || []).findIndex(m => String(m.id) === row.meal)
                    Accessible.name: editor.sioul.text("take-meal-which")
                    onActivated: index => editor.tie(row.index, row.tie, String(editor.meals[index].id), row.minutes)
                }
                SpinBox {
                    id: minutesBox

                    objectName: "takeMinutes"
                    visible: row.tied && row.tie !== "with"
                    from: 0
                    // The core's most (`medicine_extras::MINUTES_MOST`): fewer would show another number than the file's.
                    to: 360
                    stepSize: 5
                    editable: true
                    value: row.minutes
                    Accessible.name: editor.sioul.text("take-meal-minutes")
                    onValueModified: editor.tie(row.index, row.tie, row.meal, minutesBox.value)
                }
                Label {
                    visible: minutesBox.visible
                    height: minutesBox.height
                    verticalAlignment: Text.AlignVCenter
                    text: editor.sioul.text("take-meal-min")
                    color: editor.theme.muted
                }
            }
            Label {
                objectName: "takeGone"
                visible: row.gone && editor.meals !== null
                Layout.fillWidth: true
                Layout.bottomMargin: 4
                text: editor.sioul.text("take-meal-gone")
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: editor.theme.warm
            }
        }
    }
    // Ties whose take is no longer there: said; they leave when the form saves.
    Repeater {
        model: editor.meals !== null ? editor.lost : []

        delegate: Label {
            required property string modelData

            objectName: "takeLost"
            Layout.fillWidth: true
            text: editor.sioul.textWith("take-tie-lost", "time", modelData)
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.pixelSize: 13
            color: editor.theme.muted
        }
    }
    Label {
        objectName: "takesRefused"
        visible: editor.refused !== ""
        Layout.fillWidth: true
        text: editor.refused
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: editor.theme.warm
    }
    Button {
        flat: true
        implicitWidth: implicitContentWidth + leftPadding + rightPadding
        icon.name: "list-add"
        icon.color: editor.theme.text
        text: editor.sioul.text("health-add-take")
        onClicked: editor.add()
    }
}

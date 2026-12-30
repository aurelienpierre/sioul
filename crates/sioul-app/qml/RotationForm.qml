// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Roulement » on an agenda's card (custody planner, phase 1;
// `rotations::view`, `sioul.saveRotation`): what it is about, its two
// holders (a name and an address each), a pattern among the presets, its
// first Monday, handovers through school with their two times; « Poser les
// tours » saves it and lays its turns in this agenda, said with Undo. The
// rotation is read off the window's thread (`ask("rotation-view")`).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: form

    required property var sioul
    required property var theme
    // The agenda it lays its turns in, by its place ("account/id").
    property string calendar: ""
    // `rotations::view`: {rotation, exists, presets: [{id, words}]}; null while read.
    property var view: null
    property string problem: ""
    readonly property string asked: JSON.stringify({ calendar: form.calendar })

    function read() {
        if (form.calendar === "" || !form.sioul || typeof form.sioul.ask !== "function")
            return
        const kept = form.sioul.ask("rotation-view", form.asked)
        form.take(kept)
    }

    function take(text) {
        if (text === "")
            return
        form.view = JSON.parse(text)
        const r = form.view.rotation
        about.text = r.about || ""
        name1.text = (r.holders[0] || {}).name || ""
        address1.text = (r.holders[0] || {}).address || ""
        name2.text = (r.holders[1] || {}).name || ""
        address2.text = (r.holders[1] || {}).address || ""
        start.text = r.pattern.start || ""
        school.checked = r.pattern.through_place === true
        drop.text = r.pattern.drop || "08:30"
        pick.text = r.pattern.pick || "16:30"
        const kept = form.view.bag || {}
        bag.checked = kept.on === true
        things.text = (kept.items || []).join("\n")
        list.currentIndex = Math.max(0, (form.view.lists || []).findIndex(l => l.id === kept.list))
    }

    // What the form says, as `rotations::checked` takes it.
    function given() {
        const r = Object.assign({}, form.view.rotation)
        r.about = about.text.trim()
        r.calendar = form.calendar
        r.holders = [{ name: name1.text.trim(), address: address1.text.trim(), person: "", colour: "" }, { name: name2.text.trim(), address: address2.text.trim(), person: "", colour: "" }]
        r.pattern = Object.assign({}, r.pattern, { start: start.text.trim(), through_place: school.checked, drop: drop.text.trim(), pick: pick.text.trim() })
        const presets = form.view.presets || []
        const lists = form.view.lists || []
        const sack = { on: bag.checked, list: (lists[list.currentIndex] || {}).id || "", items: things.text.split("\n").map(l => l.trim()).filter(l => l !== "") }
        return { rotation: r, preset: preset.currentIndex > 0 ? presets[preset.currentIndex - 1].id : "", bag: sack }
    }

    function lay() {
        form.problem = form.sioul.saveRotation(JSON.stringify(form.given())) || ""
    }

    objectName: "rotationForm"
    spacing: 6
    onCalendarChanged: form.read()
    Component.onCompleted: form.read()

    Connections {
        target: form.sioul
        ignoreUnknownSignals: true

        function onAnswered(key, answer) {
            if (key === "rotation-view " + form.asked)
                form.take(answer)
        }
    }

    TextField {
        id: about

        objectName: "rotationAbout"
        Layout.fillWidth: true
        placeholderText: form.sioul.text("rotation-about")
        Accessible.name: form.sioul.text("rotation-about")
    }
    RowLayout {
        Layout.fillWidth: true
        spacing: 6

        Label {
            text: form.sioul.textWith("rotation-holder", "n", "1")
            color: form.theme.muted
        }
        TextField {
            id: name1

            objectName: "rotationName1"
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            placeholderText: form.sioul.text("rotation-holder-name")
        }
        TextField {
            id: address1

            objectName: "rotationAddress1"
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            placeholderText: form.sioul.text("rotation-holder-address")
            inputMethodHints: Qt.ImhEmailCharactersOnly
        }
    }
    RowLayout {
        Layout.fillWidth: true
        spacing: 6

        Label {
            text: form.sioul.textWith("rotation-holder", "n", "2")
            color: form.theme.muted
        }
        TextField {
            id: name2

            objectName: "rotationName2"
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            placeholderText: form.sioul.text("rotation-holder-name")
        }
        TextField {
            id: address2

            objectName: "rotationAddress2"
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            placeholderText: form.sioul.text("rotation-holder-address")
            inputMethodHints: Qt.ImhEmailCharactersOnly
        }
    }
    RowLayout {
        Layout.fillWidth: true
        spacing: 6

        Label {
            text: form.sioul.text("rotation-pattern")
            color: form.theme.muted
        }
        PlainComboBox {
            id: preset

            objectName: "rotationPreset"
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            // First its own pattern as written, then the presets.
            model: [form.view && form.view.exists ? form.sioul.text("rotation-pattern") : "—"].concat(form.view ? (form.view.presets || []).map(p => form.theme.plain(p.words)) : [])
            currentIndex: form.view && form.view.exists ? 0 : 1
            Accessible.name: form.sioul.text("rotation-pattern")
        }
    }
    RowLayout {
        Layout.fillWidth: true
        spacing: 6

        Label {
            text: form.sioul.text("rotation-start-day")
            color: form.theme.muted
        }
        TextField {
            id: start

            objectName: "rotationStart"
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            placeholderText: "2026-11-30"
            Accessible.name: form.sioul.text("rotation-start-day")
        }
    }
    RowLayout {
        Layout.fillWidth: true
        spacing: 6

        CheckBox {
            id: school

            objectName: "rotationSchool"
            text: form.sioul.text("rotation-through-school")
        }
        TextField {
            id: drop

            visible: school.checked
            implicitWidth: 64
            Accessible.name: form.sioul.text("rotation-through-school")
        }
        TextField {
            id: pick

            visible: school.checked
            implicitWidth: 64
            Accessible.name: form.sioul.text("rotation-through-school")
        }
    }
    // The things that go along: « Le sac habituel », a task called for each handover (`sioul_core::bag`).
    CheckBox {
        id: bag

        objectName: "rotationBag"
        Layout.fillWidth: true
        text: form.sioul.text("rotation-bag")
    }
    Label {
        visible: bag.checked
        Layout.fillWidth: true
        text: form.sioul.text("rotation-bag-help")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: form.theme.muted
    }
    TextArea {
        id: things

        objectName: "rotationBagItems"
        visible: bag.checked
        Layout.fillWidth: true
        Layout.minimumWidth: 0
        Layout.minimumHeight: 72
        placeholderText: form.sioul.text("rotation-bag-items")
        textFormat: TextEdit.PlainText
        wrapMode: TextArea.Wrap
        Accessible.name: form.sioul.text("rotation-bag-items")
    }
    RowLayout {
        visible: bag.checked
        Layout.fillWidth: true
        spacing: 6

        Label {
            text: form.sioul.text("rotation-bag-list")
            color: form.theme.muted
        }
        PlainComboBox {
            id: list

            objectName: "rotationBagList"
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            model: (form.view && form.view.lists || []).map(l => form.theme.plain(l.words))
            Accessible.name: form.sioul.text("rotation-bag-list")
        }
    }
    Label {
        objectName: "rotationProblem"
        visible: form.problem !== ""
        Layout.fillWidth: true
        text: form.problem
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: form.theme.warm
    }
    Button {
        objectName: "rotationLay"
        enabled: form.view !== null
        text: form.sioul.text("rotation-lay")
        onClicked: form.lay()
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A project: its name, and for work done for someone, who it is for, what
// an hour costs and which budget its invoices are expected in; what it is
// for, by three switches (AreaSwitches.qml: work, your admin, personal, your
// own time; nothing ticked, none, whatever its client, docs/areas.md); where
// it stands (open, waiting, closed, archived); for a new one,
// whether AI agents may read it and add to it (open unless turned off,
// docs/ai.md), changed afterwards in Settings ▸ AI agents alone. Where things stand, said
// by hand and all optional (B48): what should be true when it is done, its
// main note or file (typed, or chosen among the notes), and while it waits,
// what for and when to look at it again.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: dialog

    required property var sioul
    required property var theme
    property string projectId: ""
    property string problem: ""
    // What it is for, its kinds as the form shows them ("work+personal"); "" for unsaid: none, client or not.
    property string area: ""
    readonly property var budgets: dialog.sioul.budgets ? JSON.parse(dialog.sioul.budgets).choices || [] : []
    // Where it stands (`projects::State`): a word no Sioul knows reads as closed, its state.
    readonly property var statuses: ["open", "waiting", "closed", "archived"]

    signal saved(string id)
    signal removed

    // A new project's tie: the address of what Add… made it from, tied once saved ("" for none).
    property string tie: ""
    // The save asked and not yet told (`projectSaved`), by its token; "" for none. Written by
    // Sioul's own thread for forms, never the window's: the form waits, then closes or says why.
    property string saving: ""
    property int savings: 0
    // Closed while a save waits (Cancel, Escape): its late answer is no longer this form's, so
    // it never opens the project after the person cancelled (review 17 R17-8).
    onClosed: dialog.saving = ""
    // The notes' chooser of its main note (for the window's tests).
    readonly property var noteChooser: notePicker

    // `page` is the project's page, or null for a new one; a new one made by
    // Add… starts with `fill`'s title and its tie (`work::add_fill`).
    // Whether a new project starts open to agents: the row "What you have not set yet"
    // (`mcp.open_unsaid`) of Settings ▸ AI agents; kept when it cannot be read.
    function newProjectsOpen() {
        try {
            const row = JSON.parse(dialog.sioul.settings("parameters")).find(r => r.key === "mcp.open_unsaid")
            return row !== undefined && row.value === true
        } catch (e) {
            return false
        }
    }

    function edit(id, page, fill) {
        dialog.projectId = id
        dialog.saving = ""
        dialog.tie = id === "" && fill ? fill.tie || "" : ""
        tieHold.clear()
        dialog.problem = ""
        title.text = page ? page.title : (fill ? fill.title || "" : "")
        // For a client only when said: a project's nature is never guessed (the owner's rule of
        // 3 December 2026: personal and creative projects come first, as much as paid ones).
        isProject.checked = page ? page.for_client : fill ? fill.for_client === true : false
        client.text = page ? page.client : ""
        rate.text = page && page.rate > 0 ? String(page.rate).replace(".", Qt.locale(dialog.sioul.text("qt-locale")).decimalPoint) : ""
        budget.currentIndex = page ? Math.max(0, dialog.budgets.findIndex(b => b.id === page.budget) + 1) : 0
        status.currentIndex = page ? Math.max(0, dialog.statuses.indexOf(page.state || "open")) : 0
        dialog.area = page ? page.area || "" : ""
        outcome.text = page ? page.outcome || "" : ""
        waitingFor.text = page ? page.waiting_for || "" : ""
        lookAgain.date = page ? page.look_again || "" : ""
        record.text = page ? page.record || "" : ""
        // A new project opens to agents as "What you have not set yet" says on Settings ▸ AI
        // agents (rule 5 of 15 December 2026): kept on a profile made since then, open on an older one.
        openToAi.checked = page ? page.ai === true : dialog.newProjectsOpen()
        dialog.open()
        title.forceActiveFocus()
    }

    // An amount as typed, "62,50 €": its number, 0 when nothing is typed (the
    // invoices' rate then), NaN when it is no number (never a silent 0).
    function amount(text) {
        const typed = text.replace(/[\s€]/g, "").replace("−", "-").replace(",", ".")
        return typed === "" ? 0 : Number(typed)
    }

    // While it waits (said so, or something already said): what for, and when to look at it again.
    readonly property bool waits: dialog.statuses[status.currentIndex] === "waiting" || waitingFor.text.trim() !== "" || lookAgain.date.trim() !== ""

    function save() {
        const hourly = isProject.checked ? dialog.amount(rate.text) : 0
        if (Number.isNaN(hourly)) {
            dialog.problem = dialog.sioul.textWith("amount-unreadable", "text", rate.text.trim())
            return
        }
        const day = lookAgain.date.trim()
        if (day !== "" && !/^\d{4}-\d{2}-\d{2}$/.test(day)) {
            dialog.problem = dialog.sioul.textWith("project-look-again-wrong", "text", day)
            return
        }
        const edit = {
            title: title.text,
            kind: isProject.checked ? "project" : "",
            status: dialog.statuses[status.currentIndex] === "open" ? "" : dialog.statuses[status.currentIndex],
            client: isProject.checked ? client.text : "",
            rate: hourly,
            budget: isProject.checked && budget.currentIndex > 0 ? dialog.budgets[budget.currentIndex - 1].id : "",
            area: dialog.area,
            ai: openToAi.checked,
            outcome: outcome.text,
            waiting_for: waitingFor.text,
            look_again: day,
            record: record.text,
            tie: dialog.projectId === "" ? dialog.tie : "",
            ties: tieHold.ties
        }
        if (dialog.saving !== "")
            return
        dialog.savings += 1
        dialog.saving = "project-" + dialog.savings + "-" + Date.now()
        dialog.problem = ""
        dialog.sioul.saveProject(dialog.saving, dialog.projectId, JSON.stringify(edit))
    }

    // The save told: closed on the project, or kept open with why.
    function told(token, text) {
        if (token !== dialog.saving)
            return
        dialog.saving = ""
        let answer = {}
        try {
            answer = JSON.parse(text)
        } catch (e) {
            answer = { error: text }
        }
        if (answer.error) {
            dialog.problem = answer.error
            return
        }
        dialog.close()
        dialog.saved(answer.id)
    }

    Connections {
        target: dialog.sioul
        ignoreUnknownSignals: true

        function onProjectSaved(token, answer) {
            dialog.told(token, answer)
        }
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(480, (parent ? dialog.roomWidth : 480) - 2 * dialog.theme.gap)
    title: dialog.projectId === "" ? dialog.sioul.text("project-new") : dialog.sioul.text("project-edit")

    contentItem: GridLayout {
        columns: 2
        columnSpacing: 10
        rowSpacing: 8

        Label {
            text: dialog.sioul.text("project-field-title")
            color: dialog.theme.muted
        }
        TextField {
            id: title

            Layout.fillWidth: true
            onAccepted: dialog.save()
        }
        // What should be true when it is done: optional, the first line of "Where things stand".
        Label {
            text: dialog.sioul.text("project-field-outcome")
            color: dialog.theme.muted
        }
        TextField {
            id: outcome

            objectName: "projectOutcomeField"
            Layout.fillWidth: true
            placeholderText: dialog.sioul.text("project-field-outcome-hint")
            onAccepted: dialog.save()
        }
        Item {
            Layout.preferredHeight: 1
        }
        WrapCheckBox {
            id: isProject

            objectName: "projectForClient"
            Layout.fillWidth: true
            text: dialog.sioul.text("project-field-billable")
            ToolTip.visible: hovered
            ToolTip.text: dialog.sioul.text("project-field-billable-help")
            ToolTip.delay: 500
        }
        Label {
            visible: isProject.checked
            text: dialog.sioul.text("project-field-client")
            color: dialog.theme.muted
        }
        TextField {
            id: client

            visible: isProject.checked
            Layout.fillWidth: true
            placeholderText: dialog.sioul.text("project-field-client-hint")
        }
        Label {
            visible: isProject.checked
            text: dialog.sioul.text("project-field-rate")
            color: dialog.theme.muted
        }
        TextField {
            id: rate

            visible: isProject.checked
            Layout.fillWidth: true
            placeholderText: dialog.sioul.text("project-field-rate-hint")
            inputMethodHints: Qt.ImhFormattedNumbersOnly
        }
        Label {
            visible: isProject.checked
            text: dialog.sioul.text("project-field-budget")
            color: dialog.theme.muted
        }
        PlainComboBox {
            id: budget

            visible: isProject.checked
            Layout.fillWidth: true
            model: [dialog.sioul.text("project-no-budget")].concat(dialog.budgets.map(b => dialog.theme.plain(b.title)))
        }
        Label {
            text: dialog.sioul.text("project-field-status")
            color: dialog.theme.muted
        }
        PlainComboBox {
            id: status

            Layout.fillWidth: true
            model: dialog.statuses.map(s => dialog.sioul.text("project-status-" + s))
        }
        // While it waits: what for, when none of its tasks says it, and when to look at it again.
        Label {
            visible: dialog.waits
            text: dialog.sioul.text("project-field-waiting-for")
            color: dialog.theme.muted
        }
        TextField {
            id: waitingFor

            objectName: "projectWaitingFor"
            visible: dialog.waits
            Layout.fillWidth: true
            placeholderText: dialog.sioul.text("project-field-waiting-for-hint")
        }
        Label {
            visible: dialog.waits
            text: dialog.sioul.text("project-field-look-again")
            color: dialog.theme.muted
        }
        DateField {
            id: lookAgain

            objectName: "projectLookAgain"
            visible: dialog.waits
            Layout.fillWidth: true
            theme: dialog.theme
            sioul: dialog.sioul
            locale: Qt.locale(dialog.sioul.text("qt-locale"))
            pickLabel: dialog.sioul.text("project-field-look-again")
        }
        // Its main note or file: a path in the notes folder, typed or chosen among the notes.
        Label {
            text: dialog.sioul.text("project-field-record")
            color: dialog.theme.muted
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: 6

            TextField {
                id: record

                objectName: "projectRecordField"
                Layout.fillWidth: true
                placeholderText: dialog.sioul.text("project-field-record-hint")
            }
            Button {
                objectName: "projectRecordChoose"
                text: dialog.sioul.text("project-field-record-choose")
                onClicked: notePicker.show({ uri: "", title: title.text }, "note")
            }
        }
        Item {
            Layout.preferredHeight: 1
        }
        Label {
            Layout.fillWidth: true
            text: dialog.sioul.text("project-standing-help")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.pixelSize: 12
            color: dialog.theme.muted
        }
        // What it is for: the Projects and Time pages' filter, and its tasks' hours unless they say theirs.
        Label {
            Layout.alignment: Qt.AlignTop
            text: dialog.sioul.text("project-field-area")
            color: dialog.theme.muted
        }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2

            AreaSwitches {
                objectName: "projectArea"
                Layout.fillWidth: true
                sioul: dialog.sioul
                // « Ménage » too (M4): a project of the home's, as `projects::KINDS` says.
                kinds: ["work", "admin", "household", "personal"]
                value: dialog.area
                onPicked: value => dialog.area = value
            }
            Label {
                Layout.fillWidth: true
                text: dialog.area === "" ? dialog.sioul.text("project-area-unsaid") : dialog.sioul.text("project-area-help")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 12
                color: dialog.theme.muted
            }
        }
        // Open to AI agents unless turned off; what opening means, in one sentence. Asked once, as
        // the project is made: then changed in Settings ▸ AI agents alone (its one place, the
        // owner's plan of 14 December 2026); Change… keeps what the file says.
        Switch {
            id: openToAi

            objectName: "projectOpenToAi"
            visible: dialog.projectId === ""
            Layout.columnSpan: 2
            text: dialog.sioul.text("project-ai")
        }
        Label {
            visible: dialog.projectId === ""
            Layout.columnSpan: 2
            Layout.fillWidth: true
            text: dialog.sioul.text("project-ai-help")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.pixelSize: 12
            color: dialog.theme.muted
        }
        Label {
            visible: dialog.problem !== ""
            Layout.columnSpan: 2
            Layout.fillWidth: true
            text: dialog.problem
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: dialog.theme.warm
        }
    }

    // The buttons inside an Item: a DialogButtonBox as the footer itself closes
    // the dialog on "Save" even when saving fails, and what went wrong is never read.
    footer: Item {
        implicitWidth: buttons.implicitWidth
        implicitHeight: buttons.implicitHeight

        DialogButtonBox {
            id: buttons

            anchors.fill: parent

            // « Lier à… »: what it is saved with (creation design §2, step 8).
            TieHold {
                id: tieHold

                sioul: dialog.sioul
                theme: dialog.theme
                kind: "project"
                thingId: dialog.projectId
                DialogButtonBox.buttonRole: DialogButtonBox.ActionRole
            }
            Button {
                objectName: "projectSave"
                text: dialog.sioul.text("ui-save")
                highlighted: true
                enabled: dialog.saving === ""
                DialogButtonBox.buttonRole: DialogButtonBox.AcceptRole
            }
            Button {
                text: dialog.sioul.text("ui-cancel")
                DialogButtonBox.buttonRole: DialogButtonBox.RejectRole
            }
            // Out of the list; everything gathered under it stays where it is.
            Button {
                visible: dialog.projectId !== ""
                flat: true
                text: dialog.sioul.text("project-remove")
                DialogButtonBox.buttonRole: DialogButtonBox.ActionRole
                onClicked: removeAsk.ask(title.text, dialog.sioul.text("project-remove-ask"), dialog.sioul.text("project-remove"))
            }
            onAccepted: dialog.save()
            onRejected: dialog.close()
        }
    }

    // Its main note, chosen among the notes: "Link to…" choosing, tying nothing.
    LinkPicker {
        id: notePicker

        objectName: "projectNotePicker"
        sioul: dialog.sioul
        theme: dialog.theme
        chooseOnly: true
        onChosen: item => {
            const uri = item.uri || ""
            if (uri.startsWith("sioul:note/"))
                record.text = decodeURIComponent(uri.slice("sioul:note/".length).split("#")[0])
        }
    }

    ConfirmDialog {
        id: removeAsk

        sioul: dialog.sioul
        theme: dialog.theme
        onConfirmed: {
            const problem = dialog.sioul.removeProject(dialog.projectId)
            if (problem !== "") {
                dialog.problem = problem
                return
            }
            dialog.close()
            dialog.removed()
        }
    }
}

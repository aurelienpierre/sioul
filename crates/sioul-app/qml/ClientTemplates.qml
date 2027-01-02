// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The clients' templates (ClientsPage.qml; `clients::template`): the folders
// and the kinds of records every client's file offers. « Partir de… » a trade
// first, while there is none; then each folder and each kind, renamed, taken
// out or brought back, and a kind's own fields, each on one row: what it holds,
// its unit, its place, its choices open under it. Taking one out hides it for
// what comes next: nothing a file holds is lost. Each change is made at once,
// with « Annuler ». A folder, a kind and a field can be marked as health, where
// the rest of it opens. A trade's start proposes protections, under it, each
// left to the person (ClientProtections.qml).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: dialog

    // The page it stands on (ClientsPage.qml): its acts.
    required property var page
    required property var sioul
    required property var theme

    property var shown: ({ folders: [], kinds: [], starts: [], types: [] })
    property string problem: ""
    // The protections the start just written proposes, by id.
    property var proposes: []
    readonly property bool blank: dialog.shown.folders.length === 0 && dialog.shown.kinds.length === 0

    readonly property Asked templatesAsk: Asked {
        sioul: dialog.sioul
        kind: "clients-templates"
        onArrived: text => dialog.shown = JSON.parse(text)
    }

    function begin() {
        dialog.problem = ""
        dialog.proposes = []
        dialog.templatesAsk.again()
        dialog.open()
    }
    function act(name, asked) {
        dialog.problem = ""
        dialog.page.act(name, asked, answer => {
            dialog.problem = answer.problem
            // Refused: each box ticked or chosen shows again what is.
            if (answer.problem !== "") {
                dialog.shown = JSON.parse(JSON.stringify(dialog.shown))
                dialog.refused()
            } else if (name === "start") {
                dialog.proposes = answer.proposes || []
                if ((answer.said || "") !== "")
                    dialog.sioul.status = answer.said
            }
            dialog.templatesAsk.again()
        })
    }
    signal refused
    function evolve(what, does, more) {
        dialog.act("template", Object.assign({ what: what, does: does }, more))
    }

    Connections {
        target: dialog.sioul
        ignoreUnknownSignals: true

        function onClientsChanged() {
            if (dialog.visible)
                dialog.templatesAsk.again()
        }
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(620, (parent ? dialog.roomWidth : 620) - 2 * dialog.theme.gap)
    title: dialog.sioul.text("clients-templates")

    header: DialogHead {
        sioul: dialog.sioul
        theme: dialog.theme
        title: dialog.title
        closes: false
    }

    // One of them: its name, changed in place, « Retirer » or « Remettre », and what opens the
    // rest of it under its row, where it has more (`opens`).
    component NameLine: RowLayout {
        id: line

        property string name: ""
        property string says: ""
        property bool removed: false
        property bool opens: false
        property bool open: false

        signal toggled
        signal renamed(string name)
        signal removeAsked
        signal backAsked

        Layout.fillWidth: true
        spacing: 4

        FormField {
            id: nameField

            objectName: "templateName"
            Layout.fillWidth: true
            enabled: !line.removed
            given: [line.name]
            Accessible.name: line.name
            onEditingFinished: {
                const typed = nameField.text.trim()
                if (typed !== "" && typed !== line.name)
                    line.renamed(typed)
                else
                    nameField.kept.show()
            }
        }
        Label {
            visible: line.says !== ""
            text: line.says
            textFormat: Text.PlainText
            color: dialog.theme.muted
        }
        Button {
            objectName: "templateRemove"
            flat: true
            text: line.removed ? dialog.sioul.text("clients-template-back") : dialog.sioul.text("ui-remove")
            Accessible.name: text + ": " + line.name
            onClicked: line.removed ? line.backAsked() : line.removeAsked()
        }
        BareButton {
            objectName: "templateMore"
            Layout.preferredWidth: 40
            visible: line.opens
            text: line.open ? "▾" : "▸"
            Accessible.name: dialog.sioul.text("clients-field-settings") + ": " + line.name
            Accessible.checkable: true
            Accessible.checked: line.open
            onClicked: line.toggled()
        }
    }
    // Marked as health, or not: what it holds is then kept from AI agents with its client's invoices.
    // Taken off, what relied on it alone is health no longer: said, and kept until said so.
    component HealthBox: ColumnLayout {
        id: healthBox

        property string name: ""
        property bool on: false
        // Beside others of its kind, its name is in sight.
        property bool named: false
        property bool asks: false

        signal marked(bool on)

        onOnChanged: healthBox.asks = false
        Layout.fillWidth: true
        spacing: 2

        Connections {
            target: dialog

            function onRefused() {
                healthBox.asks = false
            }
        }
        WrapCheckBox {
            id: healthTick

            objectName: "templateHealth"
            Layout.fillWidth: true
            text: dialog.sioul.text("clients-health") + (healthBox.named ? ": " + healthBox.name : "")
            Accessible.name: dialog.sioul.text("clients-health") + ": " + healthBox.name
            checked: healthBox.on && !healthBox.asks
            onToggled: {
                healthBox.asks = healthBox.on && !checked
                if (checked && !healthBox.on)
                    healthBox.marked(true)
            }
        }
        Label {
            objectName: "templateHealthSays"
            visible: healthBox.asks
            Layout.fillWidth: true
            text: dialog.sioul.text("clients-health-unmark-says")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: dialog.theme.muted
        }
        Button {
            objectName: "templateUnmark"
            visible: healthBox.asks
            text: dialog.sioul.text("clients-health-unmark")
            Accessible.name: text + ": " + healthBox.name
            onClicked: {
                healthTick.forceActiveFocus(Qt.TabFocusReason)
                healthBox.marked(false)
            }
        }
    }
    // What the clients' files still hold in a folder taken out, and all of it moved at once.
    component EmptyLine: ColumnLayout {
        id: emptying

        required property var entry
        readonly property var places: [{ id: "", name: dialog.sioul.text("clients-no-folder") }].concat(dialog.shown.folders.filter(f => !f.removed))
        // The one chosen, by its id: the list can change under it.
        property string to: ""

        spacing: 2

        Label {
            objectName: "templateHeld"
            Layout.fillWidth: true
            text: emptying.entry.held
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: dialog.theme.muted
        }
        Flow {
            visible: emptying.entry.moves === true
            Layout.fillWidth: true
            spacing: 4

            PlainComboBox {
                objectName: "templateMoveTo"
                width: Math.min(260, emptying.width)
                model: emptying.places.map(f => dialog.theme.plain(f.name))
                currentIndex: Math.max(0, emptying.places.findIndex(f => f.id === emptying.to))
                Accessible.name: dialog.sioul.text("clients-folder") + ": " + emptying.entry.name
                onActivated: index => emptying.to = emptying.places[index].id
            }
            Button {
                objectName: "templateMoveAll"
                text: dialog.sioul.text("clients-folder-move-all")
                Accessible.name: text + ": " + emptying.entry.name
                onClicked: dialog.act("folder-empty", { id: emptying.entry.id, to: emptying.places.some(f => f.id === emptying.to) ? emptying.to : "" })
            }
        }
    }
    // Its place among the others, by one at a time.
    component MoveLine: Flow {
        id: moving

        property int at: 0
        property int count: 0
        property string name: ""

        signal moved(bool up)

        // Come to an end of the list, the keyboard goes to the button that still moves it.
        function stay(other) {
            if (other.enabled)
                other.forceActiveFocus(Qt.TabFocusReason)
        }

        visible: moving.count > 1
        Layout.fillWidth: true
        spacing: 4

        Button {
            id: upButton

            objectName: "templateUp"
            flat: true
            enabled: moving.at > 0
            text: dialog.sioul.text("clients-move-up")
            Accessible.name: text + ": " + moving.name
            onClicked: moving.moved(true)
            onActiveFocusChanged: if (!upButton.activeFocus && !upButton.enabled) Qt.callLater(moving.stay, downButton)
        }
        Button {
            id: downButton

            objectName: "templateDown"
            flat: true
            enabled: moving.at < moving.count - 1
            text: dialog.sioul.text("clients-move-down")
            Accessible.name: text + ": " + moving.name
            onClicked: moving.moved(false)
            onActiveFocusChanged: if (!downButton.activeFocus && !downButton.enabled) Qt.callLater(moving.stay, upButton)
        }
    }
    // What opens under a field's row: what it holds, its unit, whether its record's line says it,
    // its place, then a list's choices.
    component FieldSettings: ColumnLayout {
        id: settings

        required property var entry
        property string kindId: ""
        property bool lists: false
        property int at: 0
        property int count: 0
        // Whether the record's line is made of fields chosen; else of the first filled ones.
        property bool lineChosen: true
        // Its unit is written otherwise, and what is written would read in it: kept until said so.
        property bool unitAsks: false
        property bool unitSent: false
        // The type chosen, "" none: kept until the field has it. Chosen, it changes nothing by itself.
        property string wanted: ""
        readonly property bool typeAsks: settings.wanted !== "" && settings.wanted !== settings.type
        // Confirmed (the unit's, above, alike): asked once, however many presses.
        property bool typeSent: false
        readonly property string type: settings.entry.type
        // Those it can become, and its own when it is none of those offered, shown as it is.
        readonly property var types: {
            const can = dialog.shown.types.filter(t => t.id === settings.type || (settings.entry.types || []).indexOf(t.id) >= 0)
            return can.some(t => t.id === settings.type) ? can : [{ id: settings.type, name: settings.entry.type_words }].concat(can)
        }
        // Some of what is written may not read as the type chosen.
        readonly property bool warns: settings.typeAsks && (settings.entry.keeps || []).indexOf(settings.wanted) < 0

        signal changed(string does, var more)

        readonly property string unit: settings.entry.unit || ""

        onTypeChanged: {
            settings.wanted = ""
            settings.typeSent = false
            settings.unitAsks = false
        }
        onUnitChanged: {
            settings.unitAsks = false
            settings.unitSent = false
        }

        Connections {
            target: dialog

            function onRefused() {
                settings.wanted = ""
                settings.typeSent = false
                settings.unitSent = false
            }
        }

        objectName: "templateFieldSettings"
        spacing: 2

        RowLayout {
            Layout.fillWidth: true
            spacing: 4

            PlainComboBox {
                id: typeBox

                objectName: "templateType"
                Layout.fillWidth: true
                // Alone, it says what the field holds.
                enabled: settings.types.length > 1
                model: settings.types.map(t => dialog.theme.plain(t.name))
                currentIndex: settings.types.findIndex(t => t.id === (settings.wanted || settings.type))
                Accessible.name: dialog.sioul.text("clients-field-type") + ": " + settings.entry.name
                onActivated: index => {
                    settings.wanted = settings.types[index].id
                    settings.typeSent = false
                }
            }
            FormField {
                id: unitField

                objectName: "templateUnit"
                visible: settings.type === "number"
                Layout.preferredWidth: 90
                given: [settings.unit]
                placeholderText: dialog.sioul.text("clients-field-unit")
                Accessible.name: dialog.sioul.text("clients-field-unit") + ": " + settings.entry.name
                onEditingFinished: {
                    const typed = unitField.text.trim()
                    settings.unitAsks = typed !== settings.unit && settings.unit !== ""
                    settings.unitSent = false
                    if (typed !== settings.unit && !settings.unitAsks)
                        settings.changed("unit", { unit: typed })
                }
            }
        }
        Label {
            objectName: "templateTypeSays"
            visible: settings.warns
            Layout.fillWidth: true
            text: dialog.sioul.text("clients-field-retype-says")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: dialog.theme.muted
        }
        Button {
            objectName: "templateRetype"
            visible: settings.typeAsks && !settings.typeSent
            text: dialog.sioul.text("clients-field-retype")
            onClicked: {
                settings.typeSent = true
                settings.changed("type", { type: settings.wanted })
            }
        }
        Label {
            objectName: "templateUnitSays"
            visible: settings.unitAsks && unitField.visible
            Layout.fillWidth: true
            text: dialog.sioul.text("clients-field-unit-says")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: dialog.theme.muted
        }
        Button {
            objectName: "templateUnitChange"
            visible: settings.unitAsks && !settings.unitSent && unitField.visible
            text: dialog.sioul.text("clients-field-unit-change")
            onClicked: {
                settings.unitSent = true
                settings.changed("unit", { unit: unitField.text.trim() })
            }
        }
        WrapCheckBox {
            objectName: "templateShown"
            Layout.fillWidth: true
            text: dialog.sioul.text("clients-field-shown")
            checked: settings.entry.shown === true
            onToggled: settings.changed("shown", { on: checked })
        }
        Label {
            objectName: "templateLineSays"
            visible: !settings.lineChosen
            Layout.fillWidth: true
            text: dialog.sioul.text("clients-field-none-shown")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: dialog.theme.muted
        }
        HealthBox {
            name: settings.entry.name
            on: settings.entry.health === true
            onMarked: on => settings.changed("health", { on: on })
        }
        MoveLine {
            at: settings.at
            count: settings.count
            name: settings.entry.name
            onMoved: up => settings.changed("move", { up: up })
        }
        KeptRows {
            id: choiceRows

            keyOf: choice => choice.id
            list: settings.lists ? settings.entry.choices : []

            delegate: NameLine {
                required property int rowKey
                readonly property var modelData: choiceRows.entry(rowKey)

                function change(does, more) {
                    dialog.evolve("choice", does, Object.assign({ "in": settings.kindId, id: settings.entry.id, choice: modelData.id }, more))
                }

                objectName: "templateChoice"
                name: modelData.name
                removed: modelData.removed
                onRenamed: name => change("rename", { name: name })
                onRemoveAsked: change("remove", {})
                onBackAsked: change("back", {})
            }
        }
        AddLine {
            objectName: "templateChoiceAdd"
            visible: settings.lists
            hint: dialog.sioul.text("clients-choice-new")
            onAdded: name => dialog.evolve("choice", "add", { "in": settings.kindId, id: settings.entry.id, name: name })
        }
    }
    // A new one, by its name.
    component AddLine: RowLayout {
        id: adding

        property string hint: ""
        // The types a field can be; none, no choice.
        property var types: []

        signal added(string name, string type)

        function add() {
            const typed = nameNew.text.trim()
            if (typed === "")
                return
            adding.added(typed, adding.types.length > 0 ? adding.types[typeNew.currentIndex].id : "")
            nameNew.text = ""
        }

        Layout.fillWidth: true
        spacing: 4

        TextField {
            id: nameNew

            objectName: "templateNew"
            Layout.fillWidth: true
            placeholderText: dialog.theme.plain(adding.hint)
            Accessible.name: adding.hint
            onAccepted: adding.add()
        }
        PlainComboBox {
            id: typeNew

            objectName: "templateNewType"
            visible: adding.types.length > 0
            model: adding.types.map(t => dialog.theme.plain(t.name))
            Accessible.name: dialog.sioul.text("clients-field-type")
        }
        Button {
            objectName: "templateAdd"
            enabled: nameNew.text.trim() !== ""
            text: dialog.sioul.text("ui-add")
            onClicked: adding.add()
        }
    }

    contentItem: ScrollView {
        id: scroll

        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: scroll.availableWidth
            spacing: 6

            // A trade's folders and records, to begin with.
            Fold {
                objectName: "templateStarts"
                Layout.fillWidth: true
                theme: dialog.theme
                title: dialog.sioul.text("clients-start-from")
                folds: !dialog.blank

                Flow {
                    spacing: 8

                    Repeater {
                        model: dialog.shown.starts

                        delegate: Button {
                            required property var modelData

                            objectName: "templateStart"
                            text: dialog.theme.plain(modelData.name)
                            ToolTip.visible: hovered && (modelData.about || "") !== ""
                            ToolTip.text: dialog.theme.plain(modelData.about || "")
                            Accessible.description: modelData.about || ""
                            onClicked: dialog.act("start", { trade: modelData.id })
                        }
                    }
                }
            }
            ClientProtections {
                Layout.fillWidth: true
                sioul: dialog.sioul
                theme: dialog.theme
                proposes: dialog.proposes
                shown: dialog.shown
                onReadAsked: dialog.templatesAsk.again(true)
                onRefused: problem => dialog.problem = problem
            }
            DetailHead {
                theme: dialog.theme
                text: dialog.sioul.text("clients-records")
            }
            KeptRows {
                id: kindRows

                keyOf: kind => kind.id
                list: dialog.shown.kinds

                delegate: ColumnLayout {
                    id: kind

                    required property int index
                    required property int rowKey
                    readonly property var modelData: kindRows.entry(kind.rowKey)
                    property bool open: false

                    objectName: "templateKind"
                    Layout.fillWidth: true
                    spacing: 2

                    NameLine {
                        name: kind.modelData.name
                        says: kind.modelData.health === true && !(kind.open && kind.modelData.removed) ? dialog.sioul.text("clients-health") : ""
                        removed: kind.modelData.removed
                        // Put away, its health marks alone: they still count in what it holds.
                        opens: kind.modelData.removed
                        open: kind.open
                        onToggled: kind.open = !kind.open
                        onRenamed: name => dialog.evolve("kind", "rename", { id: kind.modelData.id, name: name })
                        onRemoveAsked: dialog.evolve("kind", "remove", { id: kind.modelData.id })
                        onBackAsked: dialog.evolve("kind", "back", { id: kind.modelData.id })
                    }
                    Loader {
                        active: kind.open && kind.modelData.removed
                        visible: active
                        Layout.fillWidth: true
                        Layout.leftMargin: dialog.theme.indent

                        sourceComponent: Component {
                            ColumnLayout {
                                spacing: 2

                                HealthBox {
                                    name: kind.modelData.name
                                    on: kind.modelData.health === true
                                    onMarked: on => dialog.evolve("kind", "health", { id: kind.modelData.id, on: on })
                                }
                                KeptRows {
                                    id: markedRows

                                    keyOf: field => field.id
                                    list: kind.modelData.fields.filter(f => f.health === true)

                                    delegate: HealthBox {
                                        required property int rowKey
                                        readonly property var modelData: markedRows.entry(rowKey)

                                        name: modelData.name
                                        named: true
                                        on: modelData.health === true
                                        onMarked: on => dialog.evolve("field", "health", { "in": kind.modelData.id, id: modelData.id, on: on })
                                    }
                                }
                            }
                        }
                    }
                    Fold {
                        objectName: "templateFields"
                        visible: !kind.modelData.removed
                        Layout.fillWidth: true
                        // On a phone, the fold's own step in is enough: the rest is for the names.
                        Layout.leftMargin: dialog.width < 480 ? 0 : dialog.theme.indent
                        theme: dialog.theme
                        title: dialog.sioul.text("clients-fields")
                        name: dialog.sioul.text("clients-fields") + ": " + kind.modelData.name

                        ColumnLayout {
                            spacing: 2

                            // The kind's own settings, one under the other, before its fields.
                            ColumnLayout {
                                objectName: "templateKindSettings"
                                Layout.fillWidth: true
                                spacing: 2

                                WrapCheckBox {
                                    objectName: "templateAppointments"
                                    Layout.fillWidth: true
                                    text: dialog.sioul.text("clients-kind-appointments")
                                    checked: kind.modelData.appointments === true
                                    onToggled: dialog.evolve("kind", "appointments", { id: kind.modelData.id, on: checked })
                                }
                                // One of several offered: another is chosen in its place, never none.
                                WrapRadioButton {
                                    objectName: "templateDefault"
                                    visible: kind.modelData.appointments === true && dialog.shown.kinds.filter(k => k.appointments && !k.removed).length > 1
                                    Layout.fillWidth: true
                                    text: dialog.sioul.text("clients-kind-default")
                                    checked: kind.modelData.default === true
                                    onClicked: if (kind.modelData.default !== true) dialog.evolve("kind", "default", { id: kind.modelData.id, on: true })
                                }
                                HealthBox {
                                    name: kind.modelData.name
                                    on: kind.modelData.health === true
                                    onMarked: on => dialog.evolve("kind", "health", { id: kind.modelData.id, on: on })
                                }
                                MoveLine {
                                    at: kind.index
                                    count: dialog.shown.kinds.length
                                    name: kind.modelData.name
                                    onMoved: up => dialog.evolve("kind", "move", { id: kind.modelData.id, up: up })
                                }
                            }
                            KeptRows {
                                id: fieldRows

                                keyOf: field => field.id
                                list: kind.modelData.fields

                                delegate: ColumnLayout {
                                    id: field

                                    required property int index
                                    required property int rowKey
                                    readonly property var modelData: fieldRows.entry(field.rowKey)
                                    readonly property var choices: field.modelData.choices || []
                                    readonly property bool lists: field.modelData.type === "choice" || field.modelData.type === "choices"
                                    property bool open: false

                                    function change(does, more) {
                                        dialog.evolve("field", does, Object.assign({ "in": kind.modelData.id, id: field.modelData.id }, more))
                                    }

                                    // A list without a choice yet: where they are written shows.
                                    Component.onCompleted: field.open = field.lists && field.choices.length === 0 && !field.modelData.removed

                                    objectName: "templateField"
                                    Layout.fillWidth: true
                                    spacing: 2

                                    NameLine {
                                        name: field.modelData.name
                                        // Open, the box under it says it.
                                        says: field.open ? "" : [field.modelData.type_words, field.modelData.health === true ? dialog.sioul.text("clients-health") : ""].filter(t => t !== "").join("  ·  ")
                                        removed: field.modelData.removed
                                        opens: true
                                        open: field.open
                                        onToggled: field.open = !field.open
                                        onRenamed: name => field.change("rename", { name: name })
                                        onRemoveAsked: field.change("remove", {})
                                        onBackAsked: field.change("back", {})
                                    }
                                    Label {
                                        readonly property string names: field.choices.filter(c => !c.removed).map(c => c.name).join(", ")

                                        objectName: "templateChoices"
                                        visible: names !== "" && field.lists && (!field.open || field.modelData.removed)
                                        Layout.fillWidth: true
                                        Layout.leftMargin: dialog.theme.indent
                                        text: names
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        color: dialog.theme.muted
                                    }
                                    Loader {
                                        active: field.open
                                        visible: active
                                        Layout.fillWidth: true
                                        Layout.leftMargin: dialog.theme.indent

                                        // Put away, its health mark alone.
                                        sourceComponent: field.modelData.removed ? fieldMark : fieldSettings

                                        Component {
                                            id: fieldMark

                                            HealthBox {
                                                name: field.modelData.name
                                                on: field.modelData.health === true
                                                onMarked: on => field.change("health", { on: on })
                                            }
                                        }
                                        Component {
                                            id: fieldSettings

                                            FieldSettings {
                                                entry: field.modelData
                                                kindId: kind.modelData.id
                                                lists: field.lists
                                                lineChosen: kind.modelData.line_chosen !== false
                                                at: field.index
                                                count: kind.modelData.fields.length
                                                onChanged: (does, more) => field.change(does, more)
                                            }
                                        }
                                    }
                                }
                            }
                            AddLine {
                                objectName: "templateFieldAdd"
                                hint: dialog.sioul.text("clients-field-new")
                                types: dialog.shown.types
                                onAdded: (name, type) => dialog.evolve("field", "add", { "in": kind.modelData.id, name: name, type: type })
                            }
                        }
                    }
                }
            }
            AddLine {
                objectName: "templateKindAdd"
                hint: dialog.sioul.text("clients-record-new")
                onAdded: name => dialog.evolve("kind", "add", { name: name })
            }
            DetailHead {
                theme: dialog.theme
                text: dialog.sioul.text("clients-folders")
            }
            KeptRows {
                id: folderRows

                list: dialog.shown.folders
                keyOf: folder => folder.id

                delegate: ColumnLayout {
                    id: folder

                    required property int rowKey
                    readonly property var modelData: folderRows.entry(folder.rowKey)
                    property bool open: false

                    Layout.fillWidth: true
                    spacing: 2

                    NameLine {
                        objectName: "templateFolder"
                        name: folder.modelData.name
                        says: !folder.open && (folder.modelData.health === true || folder.modelData.by === true) ? dialog.sioul.text("clients-health") : ""
                        removed: folder.modelData.removed
                        opens: true
                        open: folder.open
                        onToggled: folder.open = !folder.open
                        onRenamed: name => dialog.evolve("folder", "rename", { id: folder.modelData.id, name: name })
                        onRemoveAsked: dialog.evolve("folder", "remove", { id: folder.modelData.id })
                        onBackAsked: dialog.evolve("folder", "back", { id: folder.modelData.id })
                    }
                    Loader {
                        active: (folder.modelData.held || "") !== ""
                        visible: active
                        Layout.fillWidth: true
                        Layout.leftMargin: dialog.theme.indent
                        sourceComponent: EmptyLine {
                            entry: folder.modelData
                        }
                    }
                    Loader {
                        active: folder.open
                        visible: active
                        Layout.fillWidth: true
                        Layout.leftMargin: dialog.theme.indent

                        // In a folder marked already: said, and not taken off here.
                        sourceComponent: folder.modelData.by === true ? byFolder : ownMark
                    }
                    Component {
                        id: ownMark

                        HealthBox {
                            name: folder.modelData.name
                            on: folder.modelData.health === true
                            onMarked: on => dialog.evolve("folder", "health", { id: folder.modelData.id, on: on })
                        }
                    }
                    Component {
                        id: byFolder

                        Label {
                            objectName: "templateHealthBy"
                            text: dialog.sioul.text("clients-health-by-folder")
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: dialog.theme.muted
                        }
                    }
                }
            }
            // What does not open may be in any of the folders taken out.
            Label {
                objectName: "templateUnread"
                visible: text !== ""
                Layout.fillWidth: true
                text: dialog.shown.unread || ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: dialog.theme.muted
            }
            AddLine {
                objectName: "templateFolderAdd"
                hint: dialog.sioul.text("clients-folder-new")
                onAdded: name => dialog.evolve("folder", "add", { name: name })
            }
        }
    }

    footer: DialogFoot {
        sioul: dialog.sioul
        theme: dialog.theme
        mainText: dialog.sioul.text("ui-close")
        cancels: false
        problem: dialog.problem
        onAccepted: dialog.close()
        onRejected: dialog.close()
    }
}

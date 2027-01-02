// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Boxes read to come in together (docs/supplies.md, "Several boxes"), over the
// inventory's table: one row per box, its lot number, its expiry, how many, how
// long it keeps once opened, its domain, place and category; its name too when no
// supply has its code. Nothing is in the supplies' list before the person writes
// one box (✓, or Enter in it) or all of them. What waits is kept by Rust in a
// file of this device (`boxesread::act`), each word a moment after it is typed:
// a page change or a phone that puts Sioul away loses none.
//
// A hand scanner types a code and Enter in the field at the top, which keeps the
// caret, or in any field of a row, whose words stay as they were, those it typed
// over too. A code that came there in one piece, pasted or read by a phone's
// keyboard, is asked about: another box, or the field's own number. A code read
// again is asked about: more units, another lot, or the same box seen twice.
// What a computer read in print on a photo is marked « à vérifier » until the
// person says it is right, or types over it.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: boxes

    required property var sioul
    required property var theme
    // The supplies with a code: [{ean}], to tell a code from a lot number.
    property var known: []

    // The boxes that wait, as Rust keeps them (`boxesread::Row`), the first read first.
    property var list: []
    // Opened by the person with nothing read yet: the field for a hand scanner, and the images.
    property bool opened: false
    property string problem: ""
    // What was done last, in words ("3 boxes read").
    property string line: ""
    readonly property bool several: boxes.list.length > 1

    // « Ouvrir des images… », or the camera.
    signal readAsked
    // Codes were added: what was done of them, in words.
    signal added(string line)
    // A field reached by a key, to bring into the page's view.
    signal reached(Item item)

    // Words typed and not kept by Rust yet: {box: {field: words}}; and, once sent, the order's token.
    property var typed: ({})
    readonly property var sent: ({})
    property int tokens: 0

    readonly property int across: boxes.width < 560 ? 2 : boxes.width < 1100 ? 4 : 8
    readonly property var columns: [
        { field: "name", word: "supplies-field-name", part: 3 },
        { field: "batch", word: "supplies-col-batch", part: 1.4 },
        { field: "expiry", word: "supplies-col-expiry", part: 1.2 },
        { field: "quantity", word: "supplies-counted", part: 0.8 },
        { field: "keeps_months", word: "supplies-col-keeps", part: 1 },
        { field: "area", word: "view-filter-areas", part: 1.4 },
        { field: "place", word: "supplies-field-place", part: 1.4 },
        { field: "category", word: "supplies-field-category", part: 1.4 }
    ]
    readonly property var areaIds: ["work", "admin", "household", "leisure"]

    visible: boxes.list.length > 0 || boxes.opened
    spacing: 8

    ScannedCode {
        id: codes
    }

    // An act of `boxesread::act`, answered with its token.
    function act(what, more) {
        boxes.tokens += 1
        const token = "boxes-" + boxes.tokens + "-" + Date.now()
        boxes.sioul.supplyAct(token, "boxes", JSON.stringify(Object.assign({ "do": what }, more || {})))
        return token
    }
    function reload() {
        boxes.act("read")
    }
    // Codes read, as a reader gives them: boxes that wait.
    function add(read) {
        boxes.flush()
        boxes.opened = true
        boxes.act("add", { codes: read })
    }
    // A code typed, by a hand scanner or by hand.
    function addTyped(code) {
        const digits = String(code).replace(/\s/g, "")
        boxes.add([codes.given(digits)])
    }

    function heard(token, text) {
        if (token !== "boxes" && !token.startsWith("boxes-"))
            return
        let answer = {}
        try {
            answer = JSON.parse(text || "{}")
        } catch (e) {
            answer = {}
        }
        if (answer.act !== "boxes")
            return
        // The words this answer kept are the box's own now; those typed since stay, and those it
        // could not keep, sent again the next time.
        const kept = (answer.problem || "") === ""
        const typed = Object.assign({}, boxes.typed)
        for (const id of Object.keys(boxes.sent)) {
            for (const field of Object.keys(boxes.sent[id])) {
                if (boxes.sent[id][field].token !== token)
                    continue
                if (kept && typed[id] && typed[id][field] === boxes.sent[id][field].words) {
                    typed[id] = Object.assign({}, typed[id])
                    delete typed[id][field]
                    if (Object.keys(typed[id]).length === 0)
                        delete typed[id]
                }
                delete boxes.sent[id][field]
            }
        }
        if (Array.isArray(answer.boxes)) {
            boxes.list = answer.boxes
            for (const id of Object.keys(typed))
                if (!boxes.list.some(b => b.id === id))
                    delete typed[id]
            if (boxes.doubt !== null && !boxes.list.some(b => b.id === boxes.doubt.id))
                boxes.doubt = null
        }
        boxes.typed = typed
        boxes.problem = answer.problem || ""
        if ((answer.line || "") !== "") {
            boxes.line = answer.line
            boxes.added(answer.line)
        }
    }

    Connections {
        target: boxes.sioul
        ignoreUnknownSignals: true
        function onThingWritten(token, answer) {
            boxes.heard(token, answer)
        }
    }
    Component.onCompleted: boxes.reload()

    // A word typed: kept by Rust a moment later, or as soon as the field is left, the page too.
    function type(id, field, words) {
        const typed = Object.assign({}, boxes.typed)
        typed[id] = Object.assign({}, typed[id])
        typed[id][field] = words
        boxes.typed = typed
        soon.restart()
    }
    function flush() {
        soon.stop()
        for (const id of Object.keys(boxes.typed)) {
            for (const field of Object.keys(boxes.typed[id])) {
                const words = boxes.typed[id][field]
                const before = (boxes.sent[id] || {})[field]
                if (before && before.words === words)
                    continue
                const token = boxes.act("set", { box: id, field: field, words: words })
                boxes.sent[id] = boxes.sent[id] || {}
                boxes.sent[id][field] = { token: token, words: words }
            }
        }
    }
    Timer {
        id: soon

        interval: 400
        onTriggered: boxes.flush()
    }
    Connections {
        target: Qt.application
        function onStateChanged() {
            if (Qt.application.state !== Qt.ApplicationActive)
                boxes.flush()
        }
    }
    onVisibleChanged: boxes.flush()
    Component.onDestruction: boxes.flush()

    // What a field shows: what is typed in it, else what the box says.
    function shownOf(row, field) {
        if (boxes.asks(row.id, field))
            return boxes.doubt.words
        const typed = boxes.typed[row.id]
        return typed && typed[field] !== undefined ? typed[field] : row[field] || ""
    }
    // What it shows in pale: what its supply says already.
    function paleOf(row, field) {
        if (field === "name")
            return boxes.sioul.text("boxes-new")
        return field === "keeps_months" ? row.usual_keeps || "" : field === "area" || field === "place" || field === "category" ? row["usual_" + field] || "" : ""
    }
    function areaWords(value) {
        return boxes.areaIds.filter(a => value.split("+").indexOf(a) >= 0).map(a => boxes.sioul.text("area-filter-" + a)).join(" · ")
    }

    // One box written, or all: what is typed first, and with the order too, for a word that could
    // not be kept a moment before: never written without it.
    function write(id) {
        if (boxes.doubt !== null && boxes.doubt.id === id)
            return boxes.toDoubt()
        boxes.flush()
        boxes.act("write", { box: id, typed: { [id]: boxes.typed[id] || {} } })
    }
    function writeAll() {
        if (boxes.doubt !== null)
            return boxes.toDoubt()
        boxes.flush()
        boxes.act("write-all", { typed: boxes.typed })
    }
    // An act about one box, after what is typed of it.
    function about(what, id, more) {
        boxes.flush()
        boxes.act(what, Object.assign({ box: id }, more || {}))
    }

    // Whether a supply or a box that waits has a code.
    function owned(code) {
        return boxes.list.some(b => codes.same(b.code, code)) || (boxes.known || []).some(s => codes.same(s.ean, code))
    }
    // Enter in a field: a code typed there is a box read, and the field's words stay; else the box
    // is written, and the caret goes to the next one.
    function entered(id, field, input) {
        // What a Data Matrix says whole, lot and date with it: Rust reads it as the field at the top's.
        // Typed at the caret: what the field held after it is its own.
        const whole = codes.gs1(input.text.slice(0, input.cursorPosition))
        if (whole !== null) {
            // Typed over selected words: those come back.
            const over = input.began !== null && input.began.end === input.cursorPosition && input.began.start === whole.before.length
            boxes.type(id, field, over ? input.began.before : whole.before + input.text.slice(input.cursorPosition))
            input.typing = null
            input.began = null
            boxes.add([codes.given(whole.text)])
            return
        }
        const read = codes.box(input.typing, code => boxes.owned(code))
        if (read !== "") {
            if (boxes.asks(id, field))
                boxes.doubt = null
            else
                boxes.type(id, field, input.typing.before)
            input.typing = null
            input.began = null
            boxes.addTyped(read)
            return
        }
        if (boxes.doubt !== null && boxes.doubt.id === id)
            return
        const at = boxes.list.findIndex(b => b.id === id)
        boxes.write(id)
        boxes.focusRow(at + 1)
    }
    // A code that came in one piece in a box's field, {id, field, code, words}: another box, or the
    // field's own number. Asked as it comes; before the answer the field shows `words`, nothing of
    // them is kept, and the box is not written. Null for none.
    property var doubt: null
    function asks(id, field) {
        return boxes.doubt !== null && boxes.doubt.id === id && boxes.doubt.field === field
    }
    // The caret to the field the question is about.
    function toDoubt() {
        const cell = boxes.cells[boxes.doubt.id + ":" + boxes.doubt.field]
        if (cell)
            cell.forceActiveFocus(Qt.TabFocusReason)
    }
    // What a field holds now: a code come in one piece is asked about, anything else kept.
    function edited(id, field, input) {
        const piece = codes.inOnePiece(input.typing)
        const other = boxes.doubt
        if (piece !== "")
            boxes.doubt = { id: id, field: field, code: piece, words: input.text }
        else if (boxes.asks(id, field))
            boxes.doubt = null
        // One question at a time: what another field held stays its own.
        if (piece !== "" && other !== null && (other.id !== id || other.field !== field))
            boxes.type(other.id, other.field, other.words)
        if (piece === "")
            boxes.type(id, field, input.text)
    }
    function answerDoubt(another) {
        const asked = boxes.doubt
        if (asked === null)
            return
        if (!another)
            boxes.type(asked.id, asked.field, asked.words)
        boxes.doubt = null
        const cell = boxes.cells[asked.id + ":" + asked.field]
        if (cell) {
            cell.typing = null
            cell.began = null
            cell.forceActiveFocus(Qt.TabFocusReason)
        }
        if (another)
            boxes.addTyped(asked.code)
    }
    // Each field by "box:field".
    readonly property var cells: ({})
    // The caret to the first field to fill of the box at `at`.
    function focusRow(at) {
        const row = boxes.list[at]
        if (!row)
            return
        const wanted = (row.supply ? [] : ["name"]).concat(["batch", "expiry", "quantity"])
        const field = wanted.find(f => boxes.shownOf(row, f) === "") || "batch"
        const cell = boxes.cells[row.id + ":" + field]
        if (cell)
            cell.forceActiveFocus(Qt.TabFocusReason)
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 6

        Label {
            objectName: "boxesTitle"
            Layout.fillWidth: true
            text: boxes.list.length > 0 ? boxes.sioul.textCounted("boxes-title", boxes.list.length) : boxes.sioul.text("boxes-several")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.pixelSize: 17
            font.weight: Font.DemiBold
            color: boxes.theme.accent
        }
        RemoveButton {
            objectName: "boxesClose"
            visible: boxes.list.length === 0
            what: boxes.sioul.text("ui-close")
            onClicked: boxes.opened = false
        }
    }
    Label {
        Layout.fillWidth: true
        text: boxes.sioul.text("boxes-help")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: boxes.theme.muted
    }
    Flow {
        Layout.fillWidth: true
        spacing: 6

        TextField {
            id: scanner

            objectName: "boxesCode"
            width: Math.min(330, parent.width)
            placeholderText: boxes.theme.plain(boxes.sioul.text("boxes-code-hint"))
            Accessible.name: boxes.sioul.text("boxes-code")
            inputMethodHints: Qt.ImhPreferNumbers
            // A scanner types the next code at once: the caret stays here.
            onAccepted: {
                const typed = scanner.text.trim()
                if (typed === "")
                    return
                // Too short for any product's: said here. The rest is Rust's to read.
                if (/^[\d\s]{1,7}$/.test(typed)) {
                    boxes.problem = boxes.sioul.textWith("boxes-no-code", "what", typed)
                    scanner.selectAll()
                    return
                }
                scanner.clear()
                boxes.add([codes.given(typed)])
            }
        }
        Button {
            objectName: "boxesImages"
            text: boxes.sioul.text(Qt.platform.os === "android" ? "boxes-several" : "boxes-images")
            icon.name: Qt.platform.os === "android" ? "view-barcode-qr" : "document-open"
            icon.color: boxes.theme.text
            onClicked: boxes.readAsked()
        }
        Button {
            objectName: "boxesWriteAll"
            visible: boxes.several
            highlighted: true
            text: boxes.sioul.text("boxes-write-all")
            onClicked: boxes.writeAll()
        }
    }
    Label {
        objectName: "boxesProblem"
        visible: boxes.problem !== ""
        Layout.fillWidth: true
        text: boxes.problem
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: boxes.theme.warm
    }

    KeptRows {
        id: rows

        list: boxes.list
        keyOf: row => row.id

        delegate: Rectangle {
            id: box

            required property int rowKey
            required property int index
            readonly property var row: rows.entry(box.rowKey)
            readonly property var unchecked: box.row.unchecked || []

            objectName: "boxRow-" + box.row.id
            Layout.fillWidth: true
            implicitHeight: inside.implicitHeight + 16
            radius: 4
            color: boxes.theme.surface
            border.color: boxes.theme.line

            ColumnLayout {
                id: inside

                anchors.fill: parent
                anchors.margins: 8
                spacing: 4

                GridLayout {
                    Layout.fillWidth: true
                    columns: boxes.across
                    columnSpacing: 6
                    rowSpacing: 4

                    Repeater {
                        model: boxes.columns

                        delegate: ColumnLayout {
                            id: slot

                            required property var modelData
                            readonly property string field: slot.modelData.field
                            readonly property string word: boxes.sioul.text(slot.modelData.word)
                            readonly property bool check: box.unchecked.indexOf(slot.field) >= 0
                            readonly property string shown: boxes.shownOf(box.row, slot.field)

                            Layout.fillWidth: true
                            Layout.preferredWidth: 100 * (boxes.across === 8 ? slot.modelData.part : 1)
                            Layout.minimumWidth: 40
                            Layout.columnSpan: slot.field === "name" && boxes.across < 8 ? 2 : 1
                            Layout.alignment: Qt.AlignBottom
                            spacing: 0

                            Label {
                                objectName: "boxCheck-" + box.row.id + "-" + slot.field
                                visible: boxes.across < 8 || box.index === 0 || slot.check
                                Layout.fillWidth: true
                                text: slot.check ? slot.word + " · " + boxes.sioul.text("boxes-check") : slot.word
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                font.weight: slot.check ? Font.DemiBold : Font.Normal
                                color: slot.check ? boxes.theme.text : boxes.theme.muted
                            }
                            Loader {
                                Layout.fillWidth: true
                                sourceComponent: slot.field === "area" ? areaCell : slot.field === "name" && box.row.supply !== "" ? knownCell : typedCell
                            }
                            // The supply that has its code: named, never typed over.
                            Component {
                                id: knownCell

                                Label {
                                    objectName: "boxKnown-" + box.row.id
                                    height: Math.max(implicitHeight, fieldHeight.height)
                                    text: box.row.known || ""
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    verticalAlignment: Text.AlignVCenter
                                    font.weight: Font.DemiBold
                                    color: boxes.theme.text
                                }
                            }
                            Component {
                                id: areaCell

                                DropDown {
                                    id: area

                                    objectName: "boxArea-" + box.row.id
                                    theme: boxes.theme
                                    // As tall as the fields beside it, with a touch screen's room around it.
                                    topInset: fieldHeight.topInset
                                    bottomInset: fieldHeight.bottomInset
                                    // The supply's usual area, pale as a field's.
                                    opacity: slot.shown === "" && area.text !== "" ? 0.7 : 1
                                    text: boxes.theme.plain(boxes.areaWords(slot.shown !== "" ? slot.shown : boxes.paleOf(box.row, "area")))
                                    Accessible.name: slot.word + (area.text !== "" ? " : " + area.text : "")
                                    onClicked: areas.now().choose(box.row.id, slot.shown !== "" ? slot.shown : boxes.paleOf(box.row, "area"), area)
                                }
                            }
                            Component {
                                id: typedCell

                                TextField {
                                    id: input

                                    // The digits being typed in it (ScannedCode.qml).
                                    property var typing: null
                                    property var began: null

                                    objectName: "boxField-" + box.row.id + "-" + slot.field
                                    text: slot.shown
                                    placeholderText: boxes.theme.plain(boxes.paleOf(box.row, slot.field))
                                    horizontalAlignment: slot.field === "quantity" ? TextInput.AlignRight : TextInput.AlignLeft
                                    inputMethodHints: slot.field === "quantity" ? Qt.ImhFormattedNumbersOnly : slot.field === "expiry" ? Qt.ImhDate : Qt.ImhNone
                                    Accessible.name: slot.word + (box.row.known || box.row.name ? ", " + (box.row.known || box.row.name) : "") + (slot.check ? ", " + boxes.sioul.text("boxes-check") : "")
                                    Component.onCompleted: boxes.cells[box.row.id + ":" + slot.field] = input
                                    Component.onDestruction: {
                                        if (boxes && boxes.cells && boxes.cells[box.row.id + ":" + slot.field] === input)
                                            delete boxes.cells[box.row.id + ":" + slot.field]
                                    }
                                    onTextEdited: {
                                        input.began = codes.since(input.began, slot.shown, input.text, input.cursorPosition)
                                        input.typing = codes.after(input.typing, slot.shown, input.text, input.cursorPosition)
                                        boxes.edited(box.row.id, slot.field, input)
                                    }
                                    onActiveFocusChanged: {
                                        input.typing = null
                                        input.began = null
                                        if (!input.activeFocus)
                                            boxes.flush()
                                        else if (input.focusReason !== Qt.MouseFocusReason)
                                            boxes.reached(input)
                                    }
                                    Keys.onReturnPressed: boxes.entered(box.row.id, slot.field, input)
                                    Keys.onEnterPressed: boxes.entered(box.row.id, slot.field, input)
                                }
                            }
                        }
                    }
                }
                // A code came in one piece in one of its fields: what it is.
                Flow {
                    objectName: "boxDoubt-" + box.row.id
                    visible: boxes.doubt !== null && boxes.doubt.id === box.row.id
                    Layout.fillWidth: true
                    spacing: 6

                    Label {
                        width: Math.min(implicitWidth, parent.width)
                        height: Math.max(implicitHeight, another.height)
                        verticalAlignment: Text.AlignVCenter
                        text: boxes.doubt !== null ? boxes.sioul.textWith("boxes-doubt-ask", "what", boxes.doubt.code) : ""
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        font.weight: Font.DemiBold
                        color: boxes.theme.text
                    }
                    Button {
                        id: another

                        objectName: "boxDoubtBox-" + box.row.id
                        text: boxes.sioul.text("boxes-doubt-box")
                        onClicked: boxes.answerDoubt(true)
                    }
                    Button {
                        objectName: "boxDoubtWords-" + box.row.id
                        text: boxes.sioul.text("boxes-doubt-words")
                        onClicked: boxes.answerDoubt(false)
                    }
                }
                // Its code was read again: what that was, before it is written.
                Flow {
                    objectName: "boxAgain-" + box.row.id
                    visible: (box.row.again || 0) > 0
                    Layout.fillWidth: true
                    spacing: 6

                    Label {
                        height: units.height
                        verticalAlignment: Text.AlignVCenter
                        text: visible ? boxes.sioul.textCounted("boxes-again-ask", box.row.again) : ""
                        font.weight: Font.DemiBold
                        color: boxes.theme.text
                    }
                    Button {
                        id: units

                        objectName: "boxUnits-" + box.row.id
                        text: visible ? boxes.sioul.textCounted("boxes-again-units", (Number(String(boxes.shownOf(box.row, "quantity")).replace(",", ".")) || 1) + box.row.again) : ""
                        onClicked: boxes.about("answer", box.row.id, { what: "units" })
                    }
                    Button {
                        objectName: "boxLots-" + box.row.id
                        text: boxes.sioul.text("boxes-again-lots")
                        onClicked: boxes.about("answer", box.row.id, { what: "lots" })
                    }
                    Button {
                        objectName: "boxSame-" + box.row.id
                        text: boxes.sioul.text("boxes-again-box")
                        onClicked: boxes.about("answer", box.row.id, { what: "box" })
                    }
                }
                Flow {
                    visible: box.unchecked.length > 0
                    Layout.fillWidth: true
                    spacing: 6

                    Label {
                        height: right.height
                        verticalAlignment: Text.AlignVCenter
                        text: boxes.sioul.text("boxes-check-help")
                        color: boxes.theme.text
                    }
                    Button {
                        id: right

                        objectName: "boxRight-" + box.row.id
                        text: boxes.sioul.text("boxes-check-right")
                        onClicked: boxes.about("checked", box.row.id)
                    }
                }
                // Its code, what writing it does, and its acts.
                Flow {
                    Layout.fillWidth: true
                    spacing: 6

                    Label {
                        width: Math.min(implicitWidth, parent.width)
                        height: Math.max(implicitHeight, write.height)
                        verticalAlignment: Text.AlignVCenter
                        text: box.row.code + (box.row.supply === "" ? "" : " · " + boxes.sioul.text(box.row.archived ? "boxes-archived" : "boxes-known"))
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        font.pixelSize: 13
                        color: boxes.theme.muted
                    }
                    Button {
                        id: write

                        objectName: "boxWrite-" + box.row.id
                        text: boxes.sioul.text("boxes-write")
                        icon.name: "dialog-ok-apply"
                        icon.color: boxes.theme.text
                        onClicked: boxes.write(box.row.id)
                    }
                    Button {
                        id: same

                        objectName: "boxSpread-" + box.row.id
                        visible: boxes.several && ["area", "place", "category"].some(f => boxes.shownOf(box.row, f) !== "")
                        flat: true
                        text: boxes.sioul.text("boxes-same")
                        ToolTip.visible: same.hovered
                        ToolTip.delay: 300
                        ToolTip.text: boxes.theme.plain(boxes.sioul.text("boxes-same-help"))
                        onClicked: boxes.about("spread", box.row.id)
                    }
                    Button {
                        objectName: "boxLeave-" + box.row.id
                        flat: true
                        text: boxes.sioul.text("boxes-leave")
                        onClicked: boxes.about("leave", box.row.id)
                    }
                }
            }
        }
    }

    // A field's height, for a name only read beside fields.
    TextField {
        id: fieldHeight

        visible: false
    }

    Later {
        id: areas

        sourceComponent: Component {
            SioulMenu {
                id: menu

                objectName: "boxesAreas"
                property string key: ""
                property var ticked: []
                function choose(id, value, cell) {
                    menu.key = id
                    menu.ticked = value.split("+")
                    menu.popup(cell, 0, cell.height)
                }

                Repeater {
                    model: boxes.areaIds

                    delegate: MenuItem {
                        id: one

                        required property string modelData

                        objectName: "boxArea:" + one.modelData
                        text: boxes.theme.plain(boxes.sioul.text("area-" + one.modelData))
                        checkable: true
                        checked: menu.ticked.indexOf(one.modelData) >= 0
                        onTriggered: {
                            const on = one.checked
                            one.checked = Qt.binding(() => menu.ticked.indexOf(one.modelData) >= 0)
                            menu.ticked = boxes.areaIds.filter(a => a === one.modelData ? on : menu.ticked.indexOf(a) >= 0)
                            boxes.type(menu.key, "area", menu.ticked.join("+"))
                            boxes.flush()
                        }
                    }
                }
            }
        }
    }
}

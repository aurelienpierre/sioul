// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A supply's card (docs/supplies.md), modal, its sections headed: What it
// is, for a new product made from a code (the fields most used first, the
// rest behind "More", its own fields among them; its EAN with "Read a code",
// "Look it up" and "Compare prices", each only on a press; a product kept
// is changed on its side card, « Modifier »), From a
// code (what a code just read says, and what it can fill), In stock (the
// number, with Received… and Count again…), Items (each lot or box that
// came in, first expired first: its count, its day in, its expiry, its
// batch, its order and the order's mail; the used up folded), Planned (the
// open tasks that will use it, a flat list of links), History (its
// movements, newest first, each saying why, a task's as a link; the whole
// ledger one press away), and Archive. A new supply: its fields and its
// first count, made at Save, a code's expiry and batch with it. No colour of
// alarm anywhere: "low" and "none left" are quiet words. The supply's name,
// its category and the tasks' titles are the person's own words, drawn plain.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: card

    required property var sioul
    required property var theme
    required property var window
    // The categories in use, to choose one again; the projects: [{id, title}].
    property var categories: []
    property var projects: []
    // The supply shown; "" for a new one.
    property string supplyId: ""
    // Its card as Rust gives it (`supplies::card`); null for a new one.
    property var shown: null
    property string problem: ""
    // The whole history, past its last ten lines.
    property bool historyAll: false
    // The movement asked in place: "received", "count", "arrived" (a task to resupply done elsewhere), or "".
    property string asking: ""
    readonly property bool fresh: card.supplyId === ""
    // Ten lines of history at first.
    readonly property int historyShort: 10
    // The fields behind "More", shown.
    property bool more: false
    // What a code just read says (`supplies::code_read`), until used or left; null none.
    property var reading: null
    // What the code filled, said with Undo ({line, before}): before, the fields as they were; null none.
    property var codeFilled: null
    // The supplies' own fields (`[supplies.field.<id>]`): the card's, or read for a new supply.
    property var fieldDefs: []
    // A new supply's own fields' values, kept until Save.
    property var freshFields: ({})
    // A new supply's first item, what a code said of it: {expiry, batch}.
    property var freshItem: ({})
    // "Look it up": asked and not answered yet; then its line ("Found on Open Food Facts.").
    property bool lookingUp: false
    property string lookedUp: ""
    // The items opened for their details, by id; the used up shown.
    property var itemsOpen: ({})
    property bool usedUpShown: false
    // The item being counted again, by id; "" none.
    property string countingItem: ""
    // A new field asked in place, its name and type.
    property bool addingField: false
    readonly property string ean: card.fresh ? eanField.text.replace(/[^0-9]/g, "") : (card.shown ? card.shown.ean : "")

    // Something was saved: the page reads the supplies again.
    signal saved

    // A new supply's tie: the address of what Add… made it from, tied once made ("" for none).
    property string tie: ""

    // A new supply, its fields empty; from Add… (`fill`, `work::add_fill`), its name from the title and its tie.
    function begin(fill) {
        card.tie = fill ? fill.tie || "" : ""
        tieHold.clear()
        card.supplyId = ""
        card.shown = null
        card.reading = null
        card.codeFilled = null
        card.lookingUp = false
        card.more = false
        card.freshFields = {}
        card.freshItem = {}
        card.lookedUp = ""
        card.fieldDefs = JSON.parse(card.sioul.supplyFields())
        card.fill()
        if (fill && fill.title)
            nameField.text = fill.title
        card.open()
        nameField.forceActiveFocus()
    }

    // A supply's card, by its id.
    function show(id) {
        // A field being written is left first, saved to the one it was written for: never to the next one.
        const writing = card.contentItem.Window.activeFocusItem
        let inside = writing
        while (inside && inside !== card.contentItem)
            inside = inside.parent
        if (inside && writing.editingFinished !== undefined)
            writing.focus = false
        card.tie = ""
        card.supplyId = id
        card.historyAll = false
        card.reading = null
        card.codeFilled = null
        card.lookingUp = false
        card.more = false
        card.lookedUp = ""
        card.itemsOpen = {}
        card.usedUpShown = false
        card.countingItem = ""
        card.reload()
        card.open()
    }

    // "Read a code": the camera on a phone, an image anywhere (CodeScan.qml).
    function readCode() {
        const scan = codeScan.now()
        scan.begin()
    }

    // What a code read says, on this card (`supplies::code_read`), the code the person
    // chose and used: an EAN fills an empty one at once; a new product's fields are filled;
    // the rest is offered (an item, a link, a note). What was filled is said, with Undo
    // (`codeFilled`). `lookUp`: the person asked to look the EAN up too.
    function fromCode(read, lookUp) {
        card.problem = ""
        card.codeFilled = null
        if (read.nothing) {
            card.problem = card.sioul.text("supplies-code-none")
            return
        }
        card.reading = read
        const r = read.reading
        const filled = []
        if (card.fresh) {
            const before = { ean: eanField.text, first: firstField.text, item: card.freshItem, link: linkField.text, note: noteField.text, more: card.more }
            if (r.gtin !== "") {
                eanField.text = r.gtin
                filled.push("supplies-code-filled-ean")
            }
            if (read.count !== "") {
                firstField.text = read.count
                filled.push("supplies-code-filled-count")
            }
            // A code fills what it holds: a plain EAN read after the box's medicine code keeps the
            // expiry and batch that code filled (same product); another product's code starts afresh.
            const kept = card.sameGtin(before.ean, r.gtin) || r.gtin === "" ? card.freshItem : {}
            card.freshItem = { expiry: r.expiry !== "" ? r.expiry : (kept.expiry || ""), batch: r.batch !== "" ? r.batch : (kept.batch || "") }
            if (r.expiry !== "")
                filled.push("supplies-code-filled-expiry")
            if (r.batch !== "")
                filled.push("supplies-code-filled-batch")
            if (r.kind === "link" && r.gtin === "") {
                linkField.text = r.link
                card.more = true
                filled.push("supplies-code-filled-link")
            } else if (r.kind === "text") {
                noteField.text = r.text
                card.more = true
                filled.push("supplies-code-filled-note")
            }
            card.saidFilled(filled, before)
        } else if (r.gtin !== "" && card.shown && card.shown.ean === "" && (read.product === null || read.product.id === card.supplyId)) {
            card.change("ean", r.gtin)
            card.saidFilled(["supplies-code-filled-ean"], { ean: "" })
        }
        // The lookup sends the card's EAN: only when it is the code's (a product's card may hold another).
        if (lookUp === true && read.can_look_up && card.sameGtin(card.ean, r.gtin))
            card.lookUp()
    }

    // Whether two GTINs as typed or read name the same product (an EAN-13 and its GTIN-14 with a 0 before it).
    function sameGtin(a, b) {
        const da = String(a || "").replace(/[^0-9]/g, "")
        const db = String(b || "").replace(/[^0-9]/g, "")
        return da !== "" && db !== "" && da.padStart(14, "0") === db.padStart(14, "0")
    }

    // What the code filled, in one sentence with Undo; nothing said when it filled nothing.
    function saidFilled(keys, before) {
        if (keys.length === 0)
            return
        const what = keys.map(k => card.sioul.text(k)).join(", ")
        card.codeFilled = { line: card.sioul.textWith("supplies-code-filled", "what", what), before: before }
    }

    // Undo: the fields as they were before the code filled them.
    function undoFilled() {
        const was = card.codeFilled ? card.codeFilled.before : null
        card.codeFilled = null
        if (!was)
            return
        if (card.fresh) {
            eanField.text = was.ean
            firstField.text = was.first
            card.freshItem = was.item
            linkField.text = was.link
            noteField.text = was.note
            card.more = was.more
        } else if (was.ean !== undefined) {
            card.change("ean", was.ean)
        }
        card.reading = null
    }

    // Whether the code read names this product (or names none yet): an item of it may be added.
    function codeIsThis() {
        const read = card.reading
        return read !== null && read.reading.gtin !== "" && (read.product === null || read.product.id === card.supplyId)
    }

    // "Add an item" from what the code said: the item's fields filled.
    function itemFromCode() {
        const r = card.reading.reading
        card.ask("received")
        movedField.text = card.reading.count
        itemExpiry.date = r.expiry
        itemBatch.text = r.batch
    }

    // "Look it up", on a press: asked of Open Food Facts and its sisters.
    function lookUp() {
        if (card.ean === "" || card.lookingUp)
            return
        card.lookingUp = true
        card.lookedUp = ""
        card.sioul.supplyLookUp(card.ean)
    }

    // What the lookup found fills what is empty (a new supply's name too); nothing typed is replaced.
    function found(ean, text) {
        if (!card.lookingUp || ean !== card.ean)
            return
        card.lookingUp = false
        const f = JSON.parse(text)
        if (f.error || f.none) {
            card.lookedUp = f.error || f.line
            return
        }
        card.lookedUp = card.sioul.textWith("supplies-look-up-found", "source", f.source)
        if (card.fresh) {
            if (nameField.text.trim() === "")
                nameField.text = f.name
            if (packagingField.text.trim() === "")
                packagingField.text = f.packaging
            card.freshPicture = f.picture
            return
        }
        const change = {}
        if (card.shown.name.trim() === "" && f.name !== "")
            change.name = f.name
        if (card.shown.packaging.trim() === "" && f.packaging !== "")
            change.packaging = f.packaging
        if (card.shown.picture === "" && f.picture !== "")
            change.picture = f.picture
        if (Object.keys(change).length > 0)
            card.changeAll(change)
    }

    // "Compare prices": the browser on a web search for the EAN (Settings ▸ Supplies says which).
    function compare() {
        if (card.ean !== "")
            Qt.openUrlExternally(card.sioul.supplyCompare(card.ean))
    }

    // A field of the supplies' own changed: kept until Save on a new supply.
    function fieldChanged(id, value) {
        if (card.fresh) {
            const fields = Object.assign({}, card.freshFields)
            fields[id] = value
            card.freshFields = fields
            return
        }
        const fields = {}
        fields[id] = value
        card.change("fields", fields)
    }

    function fieldValue(id) {
        if (card.fresh)
            return card.freshFields[id] !== undefined ? card.freshFields[id] : ""
        return card.shown && card.shown.fields[id] !== undefined ? card.shown.fields[id] : ""
    }

    // An item's details opened or closed.
    function toggleItem(id) {
        const open = Object.assign({}, card.itemsOpen)
        open[id] = !open[id]
        card.itemsOpen = open
    }

    // What is known of an item changed, one field at a time.
    function itemChange(id, field, value) {
        const change = {}
        change[field] = value
        card.problem = card.sioul.supplyItemChanged(card.supplyId, id, JSON.stringify(change))
        if (card.problem === "") {
            card.reload()
            card.saved()
        }
    }

    function countItem(id, quantity) {
        card.problem = card.sioul.supplyItemCounted(card.supplyId, id, quantity)
        if (card.problem === "") {
            card.countingItem = ""
            card.reload()
            card.saved()
        }
    }

    // An item's order mail chosen among your mail ("Link to…" in its choosing mode).
    function chooseMail(id) {
        const picker = mailPicker.now()
        picker.chosenFor = id
        picker.show({ uri: "", title: card.shown ? card.shown.name : "" }, "mail")
    }

    // A new field for every supply, asked in place: a name and a type of the clients' records.
    function addField() {
        const name = newFieldName.text.trim()
        if (name === "")
            return
        card.problem = card.sioul.supplyField("add", "", name, newFieldType.types[newFieldType.currentIndex])
        if (card.problem !== "")
            return
        newFieldName.text = ""
        card.addingField = false
        if (card.fresh)
            card.fieldDefs = JSON.parse(card.sioul.supplyFields())
        else
            card.reload()
    }

    function reload() {
        if (card.fresh)
            return
        const text = card.sioul.supplyCard(card.supplyId)
        card.shown = text === "null" ? null : JSON.parse(text)
        if (card.shown === null) {
            card.close()
            return
        }
        card.fieldDefs = card.shown.field_defs
        card.fill()
    }

    // A new supply's picture, from a lookup, kept until Save.
    property string freshPicture: ""

    function fill() {
        const s = card.shown
        card.problem = ""
        card.asking = ""
        nameField.text = s ? s.name : ""
        categoryField.text = s ? s.category : ""
        areaSwitches.value = s ? s.area : ""
        unitField.text = s ? s.unit : ""
        buyField.text = s ? s.buy : ""
        sellField.text = s ? s.sell : ""
        lowField.text = s ? s.low_at : ""
        boughtField.text = s ? s.bought_by : ""
        firstField.text = ""
        projectBox.currentIndex = Math.max(0, projectBox.choices.findIndex(p => p.id === (s ? s.project : "")))
        eanField.text = s ? s.ean : ""
        skuField.text = s ? s.sku : ""
        packagingField.text = s ? s.packaging : ""
        referenceField.text = s ? s.reference : ""
        buyVatField.text = s ? s.buy_vat : ""
        linkField.text = s ? s.link : ""
        noteField.text = s ? s.note : ""
        if (!s)
            card.freshPicture = ""
    }

    // Several fields changed at once (what a lookup found).
    function changeAll(change) {
        const answer = JSON.parse(card.sioul.saveSupply(card.supplyId, JSON.stringify(change), "", "{}"))
        card.problem = answer.error || ""
        if (card.problem === "") {
            card.reload()
            card.saved()
        }
    }

    // One field changed: saved at once on a supply's card; kept in the form of a new one until Save.
    function change(field, value) {
        if (card.fresh)
            return
        const change = {}
        change[field] = value
        const answer = JSON.parse(card.sioul.saveSupply(card.supplyId, JSON.stringify(change), "", "{}"))
        card.problem = answer.error || ""
        if (card.problem === "") {
            card.reload()
            card.saved()
        }
    }

    // A new supply made of its form, with its first count (its first item, with what a code said of it).
    function make() {
        const change = { name: nameField.text, category: categoryField.text, area: areaSwitches.value, unit: unitField.text, buy: buyField.text, sell: sellField.text, low_at: lowField.text, bought_by: boughtField.text, project: projectBox.choices[projectBox.currentIndex].id, ean: eanField.text, sku: skuField.text, packaging: packagingField.text, reference: referenceField.text, buy_vat: buyVatField.text, link: linkField.text, note: noteField.text, picture: card.freshPicture, fields: card.freshFields, tie: card.tie, ties: tieHold.ties }
        const item = {}
        if (card.freshItem.expiry)
            item.expiry = card.freshItem.expiry
        if (card.freshItem.batch)
            item.batch = card.freshItem.batch
        const answer = JSON.parse(card.sioul.saveSupply("", JSON.stringify(change), firstField.text, JSON.stringify(item)))
        if (answer.error) {
            card.problem = answer.error
            return
        }
        card.saved()
        card.tie = ""
        tieHold.clear()
        card.supplyId = answer.id
        card.reading = null
        card.reload()
    }

    // Received… or Count again…, said in place: its field first.
    function ask(what) {
        card.asking = what
        movedField.text = ""
        itemExpiry.date = ""
        itemBatch.text = ""
        movedField.forceActiveFocus()
    }

    function moved() {
        let answer = ""
        if (card.asking === "arrived")
            answer = card.sioul.supplyArrived(card.shown.resupplied.uid, movedField.text)
        else if (card.asking === "received") {
            // A new item: how many, and its expiry and batch when said.
            const item = {}
            if (itemExpiry.date !== "")
                item.expiry = itemExpiry.date
            if (itemBatch.text.trim() !== "")
                item.batch = itemBatch.text
            answer = card.sioul.supplyItemAdded(card.supplyId, JSON.stringify(item), movedField.text)
            if (answer === "")
                card.reading = null
        } else
            answer = card.sioul.supplyMoved(card.supplyId, card.asking, movedField.text)
        card.problem = answer
        if (answer === "") {
            card.asking = ""
            card.reload()
            card.saved()
        }
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(560, (parent ? card.roomWidth : 560) - 2 * card.theme.gap)
    height: Math.min(implicitHeight, (parent ? card.roomHeight : 800) - 2 * card.theme.gap)
    title: card.fresh ? card.sioul.text("supplies-new") : card.theme.plain(card.shown ? card.shown.name : "")
    // Its title, and the card's ✕ at the top right; a new supply's form keeps Cancel and Save in its foot.
    header: DialogHead {
        sioul: card.sioul
        theme: card.theme
        title: card.title
        closes: !card.fresh
        onCloseAsked: card.close()
    }

    contentItem: ScrollView {
        id: scroll

        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: scroll.availableWidth
            spacing: 14

            // What a code just filled, said, with Undo.
            RowLayout {
                objectName: "supplyCodeFilled"
                visible: card.codeFilled !== null
                Layout.fillWidth: true
                spacing: 8

                CopyText {
                    sioul: card.sioul
                    theme: card.theme
                    activeFocusOnTab: false
                    copyButton: false
                    Layout.fillWidth: true
                    text: card.codeFilled ? card.codeFilled.line : ""
                    wrapMode: TextEdit.Wrap
                    color: card.theme.text
                }
                Button {
                    objectName: "supplyCodeUndo"
                    flat: true
                    text: card.sioul.text("supplies-code-undo")
                    onClicked: card.undoFilled()
                }
            }

            // A supply kept: its fields on the one side card (ThingCard.qml, side cards step 9),
            // never a second way here; this card keeps its stock, its items and its history.
            Button {
                objectName: "supplyEdit"
                visible: !card.fresh && card.window !== null && typeof card.window.openCard === "function"
                text: card.sioul.text("ui-edit")
                icon.name: "document-edit"
                icon.color: card.theme.text
                onClicked: {
                    const id = card.supplyId
                    const name = card.shown ? card.shown.name : ""
                    card.close()
                    card.window.openCard({ kind: "supply", itemId: id, title: name })
                }
            }

            // What a new product is: its fields, the most used first, the rest behind "More"
            // (a product made here from a code; one kept is changed on its side card).
            Section {
                visible: card.fresh
                theme: card.theme
                title: card.sioul.text("supplies-card-what")
                Layout.fillWidth: true

                // Its picture, when a lookup found one.
                Image {
                    visible: source.toString() !== ""
                    Layout.preferredWidth: 96
                    Layout.preferredHeight: 96
                    fillMode: Image.PreserveAspectFit
                    source: card.fresh ? card.freshPicture : (card.shown ? card.shown.picture : "")
                    sourceSize.width: 192
                    asynchronous: true
                }
                GridLayout {
                    Layout.fillWidth: true
                    columns: card.width < 420 ? 1 : 2
                    columnSpacing: 10
                    rowSpacing: 6

                    Label {
                        text: card.sioul.text("supplies-field-name")
                        color: card.theme.muted
                    }
                    TextField {
                        id: nameField

                        objectName: "supplyName"
                        Layout.fillWidth: true
                        placeholderText: card.sioul.text("supplies-field-name-hint")
                        onEditingFinished: {
                            if (card.shown && nameField.text.trim() !== "" && nameField.text !== card.shown.name)
                                card.change("name", nameField.text)
                        }
                    }
                    Label {
                        text: card.sioul.text("supplies-field-category")
                        color: card.theme.muted
                    }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 4

                        TextField {
                            id: categoryField

                            objectName: "supplyCategory"
                            Layout.fillWidth: true
                            placeholderText: card.sioul.text("supplies-field-category-hint")
                            onEditingFinished: {
                                if (card.shown && categoryField.text !== card.shown.category)
                                    card.change("category", categoryField.text)
                            }
                        }
                        // The categories in use, one press each: one kind of category, the person's words.
                        Flow {
                            visible: card.categories.length > 0
                            Layout.fillWidth: true
                            spacing: 4

                            Repeater {
                                model: card.categories

                                delegate: Button {
                                    required property string modelData

                                    flat: true
                                    font.pixelSize: 12
                                    text: card.theme.plain(modelData)
                                    onClicked: {
                                        categoryField.text = modelData
                                        if (card.shown && modelData !== card.shown.category)
                                            card.change("category", modelData)
                                    }
                                }
                            }
                        }
                    }
                    Label {
                        text: card.sioul.text("supplies-field-ean")
                        color: card.theme.muted
                    }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 4

                        TextField {
                            id: eanField

                            objectName: "supplyEan"
                            Layout.fillWidth: true
                            inputMethodHints: Qt.ImhDigitsOnly
                            placeholderText: card.sioul.text("supplies-field-ean-hint")
                            onEditingFinished: {
                                if (card.shown && eanField.text !== card.shown.ean)
                                    card.change("ean", eanField.text)
                            }
                        }
                        // Each only on a press: nothing is read, asked or opened by itself.
                        Flow {
                            Layout.fillWidth: true
                            spacing: 4

                            Button {
                                objectName: "supplyReadCode"
                                flat: true
                                text: card.sioul.text("supplies-code-read")
                                icon.name: "view-barcode-qr"
                                icon.color: card.theme.text
                                onClicked: card.readCode()
                            }
                            Button {
                                objectName: "supplyLookUp"
                                flat: true
                                enabled: card.ean !== "" && !card.lookingUp
                                text: card.lookingUp ? card.sioul.text("supplies-look-up-asking") : card.sioul.text("supplies-look-up")
                                icon.name: "edit-find"
                                icon.color: card.theme.text
                                ToolTip.visible: hovered
                                ToolTip.delay: 300
                                ToolTip.text: card.sioul.text("supplies-look-up-help")
                                onClicked: card.lookUp()
                            }
                            Button {
                                objectName: "supplyCompare"
                                flat: true
                                enabled: card.ean !== ""
                                text: card.sioul.text("supplies-compare")
                                icon.name: "internet-web-browser"
                                icon.color: card.theme.text
                                onClicked: card.compare()
                            }
                        }
                        CopyText {
                            sioul: card.sioul
                            theme: card.theme
                            activeFocusOnTab: false
                            copyButton: false
                            visible: card.lookedUp !== ""
                            Layout.fillWidth: true
                            text: card.lookedUp
                            wrapMode: TextEdit.Wrap
                            color: card.theme.muted
                        }
                    }
                    Label {
                        text: card.sioul.text("supplies-field-packaging")
                        color: card.theme.muted
                    }
                    TextField {
                        id: packagingField

                        objectName: "supplyPackaging"
                        Layout.fillWidth: true
                        placeholderText: card.sioul.text("supplies-field-packaging-hint")
                        onEditingFinished: {
                            if (card.shown && packagingField.text !== card.shown.packaging)
                                card.change("packaging", packagingField.text)
                        }
                    }
                    Label {
                        text: card.sioul.text("supplies-field-unit")
                        color: card.theme.muted
                    }
                    TextField {
                        id: unitField

                        Layout.fillWidth: true
                        placeholderText: card.sioul.text("supplies-field-unit-hint")
                        onEditingFinished: {
                            if (card.shown && unitField.text !== card.shown.unit)
                                card.change("unit", unitField.text)
                        }
                    }
                    Label {
                        text: card.sioul.text("supplies-field-low-at")
                        color: card.theme.muted
                    }
                    TextField {
                        id: lowField

                        objectName: "supplyLowAt"
                        Layout.fillWidth: true
                        inputMethodHints: Qt.ImhFormattedNumbersOnly
                        placeholderText: card.sioul.text("supplies-field-low-at-hint")
                        onEditingFinished: {
                            if (card.shown && lowField.text !== card.shown.low_at)
                                card.change("low_at", lowField.text)
                        }
                    }
                    Label {
                        text: card.sioul.text("supplies-field-for")
                        color: card.theme.muted
                    }
                    AreaSwitches {
                        id: areaSwitches

                        Layout.fillWidth: true
                        sioul: card.sioul
                        onPicked: value => {
                            areaSwitches.value = value
                            card.change("area", value)
                        }
                    }
                    // The rest behind "More": the prices, the codes, the order's ways, its own fields.
                    Button {
                        objectName: "supplyMore"
                        Layout.columnSpan: card.width < 420 ? 1 : 2
                        flat: true
                        text: card.more ? card.sioul.text("supplies-less") : card.sioul.text("supplies-more")
                        icon.name: card.more ? "go-up" : "go-down"
                        icon.color: card.theme.text
                        onClicked: card.more = !card.more
                    }
                    Label {
                        visible: card.more
                        text: card.sioul.text("supplies-field-buy-before-vat")
                        color: card.theme.muted
                    }
                    TextField {
                        id: buyField

                        visible: card.more
                        Layout.fillWidth: true
                        inputMethodHints: Qt.ImhFormattedNumbersOnly
                        onEditingFinished: {
                            if (card.shown && buyField.text !== card.shown.buy)
                                card.change("buy", buyField.text)
                        }
                    }
                    Label {
                        visible: card.more
                        text: card.sioul.text("supplies-field-buy-vat")
                        color: card.theme.muted
                    }
                    TextField {
                        id: buyVatField

                        visible: card.more
                        Layout.fillWidth: true
                        inputMethodHints: Qt.ImhFormattedNumbersOnly
                        onEditingFinished: {
                            if (card.shown && buyVatField.text !== card.shown.buy_vat)
                                card.change("buy_vat", buyVatField.text)
                        }
                    }
                    Label {
                        visible: card.more
                        text: card.sioul.text("supplies-field-sell")
                        color: card.theme.muted
                    }
                    TextField {
                        id: sellField

                        visible: card.more
                        Layout.fillWidth: true
                        inputMethodHints: Qt.ImhFormattedNumbersOnly
                        placeholderText: card.sioul.text("supplies-field-optional")
                        onEditingFinished: {
                            if (card.shown && sellField.text !== card.shown.sell)
                                card.change("sell", sellField.text)
                        }
                    }
                    Label {
                        visible: card.more
                        text: card.sioul.text("supplies-field-bought-by")
                        color: card.theme.muted
                    }
                    TextField {
                        id: boughtField

                        visible: card.more
                        Layout.fillWidth: true
                        inputMethodHints: Qt.ImhFormattedNumbersOnly
                        placeholderText: card.sioul.text("supplies-field-optional")
                        onEditingFinished: {
                            if (card.shown && boughtField.text !== card.shown.bought_by)
                                card.change("bought_by", boughtField.text)
                        }
                    }
                    Label {
                        visible: card.more
                        text: card.sioul.text("supplies-field-reference")
                        color: card.theme.muted
                    }
                    TextField {
                        id: referenceField

                        visible: card.more
                        Layout.fillWidth: true
                        onEditingFinished: {
                            if (card.shown && referenceField.text !== card.shown.reference)
                                card.change("reference", referenceField.text)
                        }
                    }
                    Label {
                        visible: card.more
                        text: card.sioul.text("supplies-field-sku")
                        color: card.theme.muted
                    }
                    TextField {
                        id: skuField

                        visible: card.more
                        Layout.fillWidth: true
                        onEditingFinished: {
                            if (card.shown && skuField.text !== card.shown.sku)
                                card.change("sku", skuField.text)
                        }
                    }
                    Label {
                        visible: card.more
                        text: card.sioul.text("supplies-field-link")
                        color: card.theme.muted
                    }
                    TextField {
                        id: linkField

                        visible: card.more
                        Layout.fillWidth: true
                        placeholderText: card.sioul.text("supplies-field-link-hint")
                        onEditingFinished: {
                            if (card.shown && linkField.text !== card.shown.link)
                                card.change("link", linkField.text)
                        }
                    }
                    Label {
                        visible: card.more
                        text: card.sioul.text("supplies-field-note")
                        color: card.theme.muted
                    }
                    TextArea {
                        id: noteField

                        visible: card.more
                        Layout.fillWidth: true
                        wrapMode: TextEdit.Wrap
                        onEditingFinished: {
                            if (card.shown && noteField.text !== card.shown.note)
                                card.change("note", noteField.text)
                        }
                    }
                    Label {
                        visible: card.more
                        text: card.sioul.text("supplies-field-project")
                        color: card.theme.muted
                    }
                    PlainComboBox {
                        id: projectBox

                        visible: card.more

                        readonly property var choices: [{ id: "", title: "—" }].concat(card.projects)

                        Layout.fillWidth: true
                        model: projectBox.choices.map(p => card.theme.plain(p.title))
                        onActivated: index => card.change("project", projectBox.choices[index].id)
                    }
                    // The supplies' own fields, as the clients' records define theirs.
                    Repeater {
                        model: card.more ? card.fieldDefs : []

                        delegate: RowLayout {
                            id: own

                            required property var modelData

                            Layout.fillWidth: true
                            Layout.columnSpan: card.width < 420 ? 1 : 2
                            spacing: 8

                            Label {
                                Layout.preferredWidth: Math.min(180, card.width * 0.3)
                                text: card.theme.plain(own.modelData.name) + (own.modelData.unit !== "" ? " (" + card.theme.plain(own.modelData.unit) + ")" : "")
                                elide: Text.ElideRight
                                color: card.theme.muted
                            }
                            CheckBox {
                                visible: own.modelData.kind === "yes-no"
                                checked: card.fieldValue(own.modelData.id) === true
                                onToggled: card.fieldChanged(own.modelData.id, checked)
                            }
                            PlainComboBox {
                                id: ownChoice

                                readonly property var choices: [{ id: "", title: "—" }].concat(own.modelData.choices)

                                visible: own.modelData.kind === "choice"
                                Layout.fillWidth: true
                                Layout.preferredWidth: 80
                                model: ownChoice.choices.map(c => card.theme.plain(c.title))
                                currentIndex: Math.max(0, ownChoice.choices.findIndex(c => c.id === card.fieldValue(own.modelData.id)))
                                onActivated: index => card.fieldChanged(own.modelData.id, ownChoice.choices[index].id)
                            }
                            TextField {
                                visible: own.modelData.kind !== "yes-no" && own.modelData.kind !== "choice"
                                Layout.fillWidth: true
                                Layout.preferredWidth: 80
                                text: String(card.fieldValue(own.modelData.id))
                                inputMethodHints: ["number", "amount"].indexOf(own.modelData.kind) >= 0 ? Qt.ImhFormattedNumbersOnly : Qt.ImhNone
                                placeholderText: own.modelData.kind === "day" ? "2026-12-31" : ""
                                onEditingFinished: {
                                    if (text !== String(card.fieldValue(own.modelData.id)))
                                        card.fieldChanged(own.modelData.id, text)
                                }
                            }
                            ToolButton {
                                icon.name: "edit-delete-remove"
                                icon.color: card.theme.muted
                                display: AbstractButton.IconOnly
                                ToolTip.visible: hovered
                                ToolTip.text: card.sioul.text("supplies-field-remove")
                                Accessible.name: ToolTip.text
                                onClicked: {
                                    card.problem = card.sioul.supplyField("remove", own.modelData.id, "", "")
                                    if (card.fresh)
                                        card.fieldDefs = JSON.parse(card.sioul.supplyFields())
                                    else
                                        card.reload()
                                }
                            }
                        }
                    }
                    // A field for every supply, asked in place.
                    Button {
                        visible: card.more && !card.addingField
                        Layout.columnSpan: card.width < 420 ? 1 : 2
                        flat: true
                        text: card.sioul.text("supplies-field-add")
                        icon.name: "list-add"
                        icon.color: card.theme.text
                        onClicked: {
                            card.addingField = true
                            newFieldName.forceActiveFocus()
                        }
                    }
                    RowLayout {
                        visible: card.more && card.addingField
                        Layout.columnSpan: card.width < 420 ? 1 : 2
                        Layout.fillWidth: true
                        spacing: 6

                        TextField {
                            id: newFieldName

                            Layout.fillWidth: true
                            placeholderText: card.sioul.text("supplies-field-add-name")
                            onAccepted: card.addField()
                        }
                        PlainComboBox {
                            id: newFieldType

                            readonly property var types: ["line", "text", "number", "amount", "day", "choice", "yes-no"]

                            model: newFieldType.types.map(t => card.sioul.text("supplies-field-type-" + t))
                        }
                        Button {
                            text: card.sioul.text("ui-ok")
                            highlighted: true
                            onClicked: card.addField()
                        }
                    }
                    Label {
                        visible: card.fresh
                        text: card.sioul.text("supplies-first-count")
                        color: card.theme.muted
                    }
                    TextField {
                        id: firstField

                        objectName: "supplyFirstCount"
                        visible: card.fresh
                        Layout.fillWidth: true
                        inputMethodHints: Qt.ImhFormattedNumbersOnly
                        placeholderText: "0"
                        onAccepted: card.make()
                    }
                }
            }

            // From a code: what a code just read says, and what it can fill.
            Section {
                objectName: "supplyFromCode"
                visible: !card.fresh && card.reading !== null
                theme: card.theme
                title: card.sioul.text("supplies-card-code")
                Layout.fillWidth: true

                CopyText {
                    sioul: card.sioul
                    theme: card.theme
                    activeFocusOnTab: false
                    copyButton: false
                    Layout.fillWidth: true
                    text: card.reading ? card.reading.line : ""
                    wrapMode: TextEdit.Wrap
                    color: card.theme.text
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: 6

                    Button {
                        objectName: "supplyCodeItem"
                        visible: card.codeIsThis()
                        // A lot is the place for an expiry: said so when the code holds one or a batch.
                        text: card.reading && (card.reading.reading.expiry !== "" || card.reading.reading.batch !== "") ? card.sioul.text("supplies-code-add-item-with") : card.sioul.text("supplies-code-add-item")
                        highlighted: true
                        onClicked: card.itemFromCode()
                    }
                    Button {
                        visible: card.reading !== null && card.reading.product !== null && card.reading.product.id !== card.supplyId
                        text: card.reading && card.reading.product ? card.theme.plain(card.sioul.textWith("supplies-code-open", "name", card.reading.product.title)) : ""
                        onClicked: {
                            const read = card.reading
                            card.show(read.product.id)
                            card.fromCode(read)
                        }
                    }
                    Button {
                        visible: card.reading !== null && card.reading.reading.link !== ""
                        text: card.sioul.text("supplies-code-keep-link")
                        onClicked: {
                            card.change("link", card.reading.reading.link)
                            card.reading = null
                        }
                    }
                    Button {
                        visible: card.reading !== null && card.reading.reading.text !== ""
                        text: card.sioul.text("supplies-code-keep-note")
                        onClicked: {
                            card.change("note", card.reading.reading.text)
                            card.reading = null
                        }
                    }
                    Button {
                        flat: true
                        text: card.sioul.text("supplies-code-leave")
                        onClicked: card.reading = null
                    }
                }
            }

            // In stock: the number, and the two ways to change it.
            Section {
                visible: !card.fresh && card.shown !== null
                theme: card.theme
                title: card.sioul.text("supplies-card-stock")
                Layout.fillWidth: true

                Label {
                    objectName: "supplyStock"
                    Layout.fillWidth: true
                    text: card.shown ? card.shown.stock_text : ""
                    textFormat: Text.PlainText
                    font.pixelSize: 22
                    color: card.theme.text
                }
                CopyText {
                    sioul: card.sioul
                    theme: card.theme
                    activeFocusOnTab: false
                    copyButton: false
                    Layout.fillWidth: true
                    text: card.shown ? card.shown.line : ""
                    wrapMode: TextEdit.Wrap
                    color: card.theme.muted
                }
                // A stock under zero, said as it is: counting again sets it right.
                Label {
                    visible: card.shown !== null && card.shown.under_zero === true
                    Layout.fillWidth: true
                    text: card.sioul.text("supplies-under-zero")
                    wrapMode: Text.Wrap
                    color: card.theme.muted
                }
                // A task to resupply done elsewhere, its arrival not said: asked here, once.
                CopyText {
                    sioul: card.sioul
                    theme: card.theme
                    activeFocusOnTab: false
                    copyButton: false
                    visible: card.shown !== null && card.shown.resupplied !== null && card.shown.resupplied !== undefined
                    Layout.fillWidth: true
                    text: card.shown && card.shown.resupplied ? card.sioul.textArgs("supplies-resupplied", JSON.stringify({ title: card.shown.resupplied.title, day: card.shown.resupplied.day })) : ""
                    wrapMode: TextEdit.Wrap
                    color: card.theme.text
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: 6

                    Button {
                        objectName: "supplyReceived"
                        text: card.sioul.text("supplies-received")
                        onClicked: card.ask("received")
                    }
                    Button {
                        objectName: "supplyCountAgain"
                        text: card.sioul.text("supplies-count-again")
                        onClicked: card.ask("count")
                    }
                    Button {
                        visible: card.shown !== null && card.shown.resupplied !== null && card.shown.resupplied !== undefined
                        text: card.sioul.text("supplies-arrived-title")
                        onClicked: card.ask("arrived")
                    }
                }
                // The number asked in place.
                RowLayout {
                    visible: card.asking !== ""
                    Layout.fillWidth: true
                    spacing: 6

                    Label {
                        Layout.fillWidth: true
                        text: card.asking === "count" ? card.sioul.text("supplies-count-ask") : card.sioul.text("supplies-received-ask")
                        wrapMode: Text.Wrap
                        color: card.theme.muted
                    }
                    TextField {
                        id: movedField

                        objectName: "supplyMovedField"
                        Layout.preferredWidth: 90
                        inputMethodHints: Qt.ImhFormattedNumbersOnly
                        horizontalAlignment: Text.AlignRight
                        onAccepted: card.moved()
                    }
                    Button {
                        objectName: "supplyMovedOk"
                        text: card.sioul.text("ui-ok")
                        highlighted: true
                        onClicked: card.moved()
                    }
                }
                // A new item's expiry and batch, when known (a code fills them).
                GridLayout {
                    visible: card.asking === "received"
                    Layout.fillWidth: true
                    columns: card.width < 420 ? 1 : 2
                    columnSpacing: 10
                    rowSpacing: 6

                    Label {
                        text: card.sioul.text("supplies-item-expiry")
                        color: card.theme.muted
                    }
                    DateField {
                        id: itemExpiry

                        objectName: "supplyItemExpiry"
                        Layout.fillWidth: true
                        theme: card.theme
                        sioul: card.sioul
                        pickLabel: card.sioul.text("supplies-item-expiry")
                    }
                    Label {
                        text: card.sioul.text("supplies-item-batch-label")
                        color: card.theme.muted
                    }
                    TextField {
                        id: itemBatch

                        objectName: "supplyItemBatch"
                        Layout.fillWidth: true
                        placeholderText: card.sioul.text("supplies-field-optional")
                    }
                }
            }

            // Items: each lot or box that came in, first expired first; the used up folded.
            Section {
                objectName: "supplyItems"
                visible: !card.fresh && card.shown !== null && (card.shown.items.length > 0 || card.shown.used_up.length > 0)
                theme: card.theme
                title: card.sioul.text("supplies-card-items")
                Layout.fillWidth: true

                Repeater {
                    model: card.shown ? card.shown.items.concat(card.usedUpShown ? card.shown.used_up : []) : []

                    delegate: ColumnLayout {
                        id: lot

                        required property var modelData
                        readonly property bool opened: card.itemsOpen[lot.modelData.id] === true

                        Layout.fillWidth: true
                        spacing: 4

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 6

                            CopyText {
                                sioul: card.sioul
                                theme: card.theme
                                activeFocusOnTab: false
                                copyButton: false
                                Layout.fillWidth: true
                                text: lot.modelData.line
                                wrapMode: TextEdit.Wrap
                                color: lot.modelData.quantity > 0 ? card.theme.text : card.theme.muted
                            }
                            Button {
                                flat: true
                                text: lot.opened ? card.sioul.text("supplies-item-less") : card.sioul.text("supplies-item-details")
                                onClicked: card.toggleItem(lot.modelData.id)
                            }
                        }
                        GridLayout {
                            visible: lot.opened
                            Layout.fillWidth: true
                            Layout.leftMargin: 12
                            columns: card.width < 420 ? 1 : 2
                            columnSpacing: 10
                            rowSpacing: 6

                            Label {
                                text: card.sioul.text("supplies-item-in-label")
                                color: card.theme.muted
                            }
                            DateField {
                                Layout.fillWidth: true
                                theme: card.theme
                                sioul: card.sioul
                                date: lot.modelData.came_in
                                pickLabel: card.sioul.text("supplies-item-in-label")
                                onEdited: card.itemChange(lot.modelData.id, "in", date)
                            }
                            Label {
                                text: card.sioul.text("supplies-item-expiry")
                                color: card.theme.muted
                            }
                            DateField {
                                Layout.fillWidth: true
                                theme: card.theme
                                sioul: card.sioul
                                date: lot.modelData.expiry
                                pickLabel: card.sioul.text("supplies-item-expiry")
                                onEdited: card.itemChange(lot.modelData.id, "expiry", date)
                            }
                            Label {
                                text: card.sioul.text("supplies-item-batch-label")
                                color: card.theme.muted
                            }
                            TextField {
                                Layout.fillWidth: true
                                text: lot.modelData.batch
                                onEditingFinished: {
                                    if (text !== lot.modelData.batch)
                                        card.itemChange(lot.modelData.id, "batch", text)
                                }
                            }
                            Label {
                                text: card.sioul.text("supplies-item-order")
                                color: card.theme.muted
                            }
                            TextField {
                                Layout.fillWidth: true
                                text: lot.modelData.order
                                placeholderText: card.sioul.text("supplies-item-order-hint")
                                onEditingFinished: {
                                    if (text !== lot.modelData.order)
                                        card.itemChange(lot.modelData.id, "order", text)
                                }
                            }
                            Label {
                                text: card.sioul.text("supplies-item-order-mail")
                                color: card.theme.muted
                            }
                            Flow {
                                Layout.fillWidth: true
                                spacing: 4

                                Button {
                                    visible: lot.modelData.order_mail !== ""
                                    flat: true
                                    text: card.theme.plain(lot.modelData.order_mail_title !== "" ? lot.modelData.order_mail_title : card.sioul.text("supplies-item-order-mail-one"))
                                    onClicked: {
                                        card.close()
                                        card.window.openThing({ kind: "mail", uri: lot.modelData.order_mail, title: lot.modelData.order_mail_title })
                                    }
                                }
                                Button {
                                    flat: true
                                    text: lot.modelData.order_mail === "" ? card.sioul.text("supplies-item-order-mail-choose") : card.sioul.text("supplies-item-order-mail-other")
                                    onClicked: card.chooseMail(lot.modelData.id)
                                }
                                Button {
                                    visible: lot.modelData.order_mail !== ""
                                    flat: true
                                    text: card.sioul.text("supplies-item-order-mail-off")
                                    onClicked: card.itemChange(lot.modelData.id, "order_mail", "")
                                }
                            }
                            // Counted again, this item alone: the product's total follows.
                            Label {
                                text: card.sioul.text("supplies-item-count-label")
                                color: card.theme.muted
                            }
                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 6

                                TextField {
                                    id: lotCount

                                    Layout.preferredWidth: 90
                                    inputMethodHints: Qt.ImhFormattedNumbersOnly
                                    horizontalAlignment: Text.AlignRight
                                    placeholderText: card.theme.plain(lot.modelData.quantity_text)
                                    onAccepted: card.countItem(lot.modelData.id, lotCount.text)
                                }
                                Button {
                                    text: card.sioul.text("supplies-item-count")
                                    onClicked: card.countItem(lot.modelData.id, lotCount.text)
                                }
                            }
                        }
                    }
                }
                Button {
                    visible: card.shown !== null && card.shown.used_up.length > 0
                    flat: true
                    text: card.usedUpShown ? card.sioul.text("supplies-items-used-up-hide") : card.sioul.textArgs("supplies-items-used-up", JSON.stringify({ n: card.shown ? card.shown.used_up.length : 0 }))
                    onClicked: card.usedUpShown = !card.usedUpShown
                }
            }

            // Planned: the open tasks that will use it, a flat list of links.
            Section {
                visible: !card.fresh && card.shown !== null
                theme: card.theme
                title: card.sioul.text("supplies-card-planned")
                Layout.fillWidth: true

                Label {
                    visible: card.shown !== null && card.shown.planned_tasks.length === 0
                    Layout.fillWidth: true
                    text: card.sioul.text("supplies-card-planned-none")
                    wrapMode: Text.Wrap
                    color: card.theme.muted
                }
                Repeater {
                    model: card.shown ? card.shown.planned_tasks : []

                    delegate: Button {
                        required property var modelData

                        Layout.fillWidth: true
                        flat: true
                        text: card.theme.plain(modelData.title + " · " + modelData.quantity)
                        onClicked: {
                            card.close()
                            card.window.openTask(modelData.uid)
                        }
                    }
                }
                Button {
                    visible: card.shown !== null && card.shown.resupply !== null && card.shown.resupply !== undefined
                    Layout.fillWidth: true
                    flat: true
                    text: card.shown && card.shown.resupply ? card.theme.plain(card.shown.resupply.title) : ""
                    onClicked: {
                        card.close()
                        card.window.openTask(card.shown.resupply.uid)
                    }
                }
            }

            // History: its movements, newest first, each saying why; the whole of it one press away.
            Section {
                visible: !card.fresh && card.shown !== null
                theme: card.theme
                title: card.sioul.text("supplies-card-history")
                Layout.fillWidth: true

                Label {
                    visible: card.shown !== null && card.shown.history.length === 0
                    Layout.fillWidth: true
                    text: card.sioul.text("supplies-history-none")
                    wrapMode: Text.Wrap
                    color: card.theme.muted
                }
                Repeater {
                    model: card.shown ? (card.historyAll ? card.shown.history : card.shown.history.slice(0, card.historyShort)) : []

                    delegate: ColumnLayout {
                        id: moved

                        required property var modelData

                        Layout.fillWidth: true
                        spacing: 0

                        CopyText {
                            sioul: card.sioul
                            theme: card.theme
                            activeFocusOnTab: false
                            copyButton: false
                            Layout.fillWidth: true
                            text: moved.modelData.when + " · " + moved.modelData.line + " → " + moved.modelData.after
                            wrapMode: TextEdit.Wrap
                            color: card.theme.text
                        }
                        Button {
                            visible: moved.modelData.task !== "" && moved.modelData.task_title !== ""
                            flat: true
                            font.pixelSize: 12
                            text: card.theme.plain(moved.modelData.task_title)
                            onClicked: {
                                card.close()
                                card.window.openTask(moved.modelData.task)
                            }
                        }
                    }
                }
                Button {
                    visible: card.shown !== null && !card.historyAll && card.shown.history.length > card.historyShort
                    flat: true
                    text: card.sioul.text("supplies-history-all")
                    onClicked: card.historyAll = true
                }
            }

            Button {
                objectName: "supplyArchive"
                visible: !card.fresh && card.shown !== null
                flat: true
                text: card.shown && card.shown.archived ? card.sioul.text("supplies-unarchive") : card.sioul.text("supplies-archive")
                icon.name: "archive-insert"
                icon.color: card.theme.text
                onClicked: card.change("archived", !card.shown.archived)
            }
            CopyText {
                sioul: card.sioul
                theme: card.theme
                activeFocusOnTab: false
                copyButton: false
                visible: card.problem !== ""
                Layout.fillWidth: true
                text: card.problem
                wrapMode: TextEdit.Wrap
                color: card.theme.warm
            }
        }
    }

    // "Read a code", made the first time.
    Later {
        id: codeScan

        sourceComponent: Component {
            CodeScan {
                sioul: card.sioul
                theme: card.theme
                onRead: (codes, lookUp) => card.fromCode(JSON.parse(card.sioul.supplyCodeRead(card.supplyId, JSON.stringify(codes))), lookUp)
            }
        }
    }

    // An item's order mail, chosen among your mail: "Link to…" choosing, tying nothing.
    Later {
        id: mailPicker

        sourceComponent: Component {
            LinkPicker {
                property string chosenFor: ""

                sioul: card.sioul
                theme: card.theme
                chooseOnly: true
                onChosen: item => card.itemChange(chosenFor, "order_mail", item.uri)
            }
        }
    }

    // "Look it up" answered.
    Connections {
        target: card.sioul

        function onSupplyFound(ean, found) {
            card.found(ean, found)
        }
    }

    // The buttons inside an Item: a DialogButtonBox as the footer itself closes
    // the dialog on "Save" even when saving fails, and what went wrong is never read.
    // A new supply's form alone: a supply's card closes by its ✕, its body to the bottom.
    footer: Item {
        objectName: "supplyFoot"
        visible: card.fresh
        implicitWidth: buttons.implicitWidth
        implicitHeight: card.fresh ? buttons.implicitHeight : 0

        DialogButtonBox {
            id: buttons

            anchors.fill: parent

            // « Lier à… »: what a new supply is made with (creation design §2, step 8).
            TieHold {
                id: tieHold

                visible: card.fresh
                sioul: card.sioul
                theme: card.theme
                DialogButtonBox.buttonRole: DialogButtonBox.ActionRole
            }
            Button {
                objectName: "supplySave"
                visible: card.fresh
                text: card.sioul.text("ui-save")
                highlighted: true
                DialogButtonBox.buttonRole: DialogButtonBox.AcceptRole
            }
            Button {
                text: card.sioul.text("ui-cancel")
                DialogButtonBox.buttonRole: DialogButtonBox.RejectRole
            }
            onAccepted: card.make()
            onRejected: card.close()
        }
    }
}

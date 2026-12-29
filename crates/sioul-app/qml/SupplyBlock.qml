// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A supply's own block on its side card (ThingCard.qml, the table's `supply-lots`,
// `supply-planned`, `supply-history`; card-unity step 14): what a code read from the Stocks page
// says and what it can fill; In stock (the number, « Reçu… », « Recompter… », and « Arrivé » for
// a task to resupply done elsewhere, each asked in place); its lots, first expired first, each
// with its day in, its expiry, its batch, its order, the order's mail and its own count, the used
// up folded; the open tasks that will use it and its task to resupply, as links; its history,
// newest first, each line saying why, the whole of it one press away; « Chercher » and «
// Comparer » once it has an EAN; « Archiver »; a field for every supply. Its fields are the
// card's own.
//
// Read off the window's thread (`ask("supply-card")`, `supplies::card`); its acts made by the
// forms' thread (`supplyAct`, `supplies::act`), each answered by `thingWritten` with its token.
// No colour of alarm: "low" and "none left" are quiet words. The supply's name, its lots' words
// and the tasks' titles are the person's own, drawn plain.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: block

    required property var sioul
    required property var theme
    property var window: null
    property string supplyId: ""
    // A code read from the Stocks page, given by the card's host at each opening ({read,
    // lookUp, made}: `made` when the card made the supply from it), null between two: taken
    // once for each time it is given.
    property var asked: null
    property var taken: null
    // What a code read says (`supplies::code_read`), until used or left; null none.
    property var reading: null
    // Made from that code: its EAN, its count or its link were the new card's already.
    property bool readingMade: false
    // The lookup the code asked for, once the card says its EAN.
    property bool lookUpWanted: false
    property string problem: ""
    property bool historyAll: false
    readonly property int historyShort: 10
    // The movement asked in place: "received", "count", "arrived" (a task to resupply done
    // elsewhere), or "".
    property string asking: ""
    // The lots opened for their details, by id; the used up shown.
    property var itemsOpen: ({})
    property bool usedUpShown: false
    // « Chercher »: asked and not answered yet; then its line.
    property bool lookingUp: false
    property string lookedUp: ""
    // A field for every supply, asked in place.
    property bool addingField: false
    readonly property bool narrow: block.width < 420

    // Its card (`supplies::card`), read off the window's thread; null before it comes and for
    // one gone. Another supply's answer is never this one's.
    readonly property Asked cardAsk: Asked {
        sioul: block.sioul
        kind: "supply-card"
        args: block.supplyId !== "" ? JSON.stringify({ id: block.supplyId }) : ""
    }
    readonly property var shown: {
        if (block.supplyId === "" || block.cardAsk.text === "" || block.cardAsk.textKey !== block.cardAsk.kind + " " + block.cardAsk.args)
            return null
        const read = JSON.parse(block.cardAsk.text)
        return read && read.id === block.supplyId ? read : null
    }
    readonly property string ean: block.shown ? block.shown.ean || "" : ""
    // A medicine's code never leaves: no « Chercher », no « Comparer » (supplies.rs, `medicine`).
    readonly property bool medicine: block.shown ? block.shown.medicine === true : false

    // A field of the side card to change (a code's link or note kept): the card writes it,
    // said with « Annuler ».
    signal fieldAsked(string field, var value)
    // A lookup found nothing: the card's name is to be typed, its field ready for it.
    signal nameWanted
    // A field for every supply added or taken off: the card reads its own fields again.
    signal changed

    function reload() {
        if (block.supplyId !== "" && block.sioul)
            block.cardAsk.again()
    }

    onSupplyIdChanged: {
        block.problem = ""
        block.asking = ""
        block.historyAll = false
        block.itemsOpen = {}
        block.usedUpShown = false
        block.lookingUp = false
        block.lookedUp = ""
        block.addingField = false
        Qt.callLater(block.reload)
    }
    Component.onCompleted: {
        Qt.callLater(block.reload)
        block.takeAsked()
    }
    onAskedChanged: {
        if (block.asked === null)
            block.taken = null
        else
            block.takeAsked()
    }
    onShownChanged: block.lookUpIfWanted()

    // ---------------------------------------------------------------- the acts

    // The acts asked and not answered yet, by token: {act, id, then}.
    property var pending: ({})
    property int acts: 0
    function busy(names) {
        return Object.keys(block.pending).some(token => names.indexOf(block.pending[token].act) >= 0 && block.pending[token].id === block.supplyId)
    }
    function act(name, args, then) {
        if (block.supplyId === "" && name !== "field" && name !== "compare")
            return
        block.acts += 1
        const token = "supply-" + name + " " + block.supplyId + " " + Date.now() + " " + block.acts
        const next = Object.assign({}, block.pending)
        next[token] = { act: name, id: block.supplyId, then: then || null }
        block.pending = next
        block.sioul.supplyAct(token, name, JSON.stringify(Object.assign({ id: block.supplyId }, args)))
    }
    function heard(token, text) {
        if (token === "" || !Object.prototype.hasOwnProperty.call(block.pending, token))
            return
        const asked = block.pending[token]
        const next = Object.assign({}, block.pending)
        delete next[token]
        block.pending = next
        const answer = JSON.parse(text || "{}")
        const problem = answer.problem || ""
        // The card shows another supply now: its problem in the status line, nothing else.
        if (asked.id !== block.supplyId) {
            if (problem !== "")
                block.sioul.status = problem
            return
        }
        block.problem = problem
        if (asked.then)
            asked.then(answer)
        if (problem === "")
            block.cardAsk.againSaid()
    }
    // Put away while an act is asked (its card closed: a phone unloads it): each answer left to
    // the window's card host, which says its problem in the status line.
    Component.onDestruction: {
        const left = Object.keys(block.pending)
        const host = block.window ? block.window.cardHost : null
        if (left.length > 0 && host && typeof host.actsLeft === "function")
            host.actsLeft(left)
    }

    // « Reçu… », « Recompter… » or « Arrivé », asked in place: its field first.
    function ask(what) {
        block.asking = what
        block.problem = ""
        movedField.text = ""
        itemExpiry.date = ""
        itemBatch.text = ""
        movedField.forceActiveFocus()
    }

    // The number asked said: a lot come in, a count, a task's arrival. A second press while one
    // is asked makes nothing (two presses, one lot).
    function moved() {
        if (block.asking === "" || block.shown === null || block.busy(["received", "count", "arrived"]))
            return
        const done = answer => {
            if ((answer.problem || "") === "")
                block.asking = ""
        }
        if (block.asking === "arrived") {
            if (!block.shown.resupplied)
                return
            block.act("arrived", { task: block.shown.resupplied.uid, quantity: movedField.text }, done)
        } else if (block.asking === "received") {
            // A lot of its own: how many, and its expiry and batch when said.
            const known = {}
            if (itemExpiry.date !== "")
                known.expiry = itemExpiry.date
            if (itemBatch.text.trim() !== "")
                known.batch = itemBatch.text
            block.act("received", { quantity: movedField.text, known: known }, answer => {
                if ((answer.problem || "") === "")
                    block.reading = null
                done(answer)
            })
        } else {
            block.act("count", { quantity: movedField.text }, done)
        }
    }

    // What is known of a lot changed, one field at a time.
    function itemChange(id, field, value) {
        const change = {}
        change[field] = value
        block.act("lot", { lot: id, change: change })
    }

    // A lot counted again, alone: the supply's total follows.
    function countItem(id, quantity) {
        block.act("lot-count", { lot: id, quantity: quantity })
    }

    function toggleItem(id) {
        const open = Object.assign({}, block.itemsOpen)
        open[id] = !open[id]
        block.itemsOpen = open
    }

    // A lot's order mail chosen among your mail (« Lier à… » in its choosing mode).
    function chooseMail(id) {
        const picker = mailPicker.now()
        picker.chosenFor = id
        picker.show({ uri: "", title: block.shown ? block.shown.name : "" }, "mail")
    }

    function archive() {
        if (block.shown !== null)
            block.act("save", { change: { archived: !block.shown.archived } })
    }

    // A field for every supply: a name and a type of the clients' records.
    function addField() {
        const name = newFieldName.text.trim()
        if (name === "" || block.busy(["field"]))
            return
        block.act("field", { action: "add", field: "", name: name, type: newFieldType.types[newFieldType.currentIndex] }, answer => {
            if ((answer.problem || "") !== "")
                return
            newFieldName.text = ""
            block.addingField = false
            block.changed()
        })
    }
    function removeField(id) {
        block.act("field", { action: "remove", field: id }, answer => {
            if ((answer.problem || "") === "")
                block.changed()
        })
    }

    // ---------------------------------------------------------------- a code, « Chercher », « Comparer »

    // The code given by the host, taken once: what it says shown, the lookup it asked for made
    // once the card says its EAN.
    function takeAsked() {
        const asked = block.asked
        if (!asked || !asked.read || asked === block.taken)
            return
        block.taken = asked
        block.reading = asked.read
        block.readingMade = asked.made === true
        block.lookedUp = ""
        block.lookUpWanted = asked.lookUp === true && asked.read.can_look_up === true
        block.lookUpIfWanted()
    }
    function lookUpIfWanted() {
        if (!block.lookUpWanted || block.shown === null || block.reading === null)
            return
        block.lookUpWanted = false
        // The lookup sends the card's EAN: only when it is the code's.
        if (block.sameGtin(block.ean, block.reading.reading.gtin))
            block.lookUp()
    }

    // Whether two GTINs as typed or read name the same product (an EAN-13 and its GTIN-14 with a 0 before it).
    function sameGtin(a, b) {
        const da = String(a || "").replace(/[^0-9]/g, "")
        const db = String(b || "").replace(/[^0-9]/g, "")
        return da !== "" && db !== "" && da.padStart(14, "0") === db.padStart(14, "0")
    }

    // A lot may be added from what the code read says: its product is this one (or none yet), and
    // the code did not make this supply (its count, expiry and batch were its first lot then:
    // review 85 R85-1).
    readonly property bool codeLot: block.reading !== null && block.reading.reading.gtin !== "" && (block.reading.product === null || block.reading.product.id === block.supplyId) && !block.readingMade
    readonly property bool codeLink: block.reading !== null && block.reading.reading.link !== "" && block.shown !== null && block.shown.link !== block.reading.reading.link
    readonly property bool codeNote: block.reading !== null && block.reading.reading.text !== "" && block.shown !== null && block.shown.note !== block.reading.reading.text

    // « Ajouter un lot » from what the code said: the lot's fields filled.
    function itemFromCode() {
        const r = block.reading.reading
        block.ask("received")
        movedField.text = block.reading.count
        itemExpiry.date = r.expiry
        itemBatch.text = r.batch
    }

    // « Chercher », on a press: asked of Open Food Facts and its sisters (on a thread of its own).
    function lookUp() {
        if (block.ean === "" || block.lookingUp || block.medicine)
            return
        block.lookingUp = true
        block.lookedUp = ""
        block.sioul.supplyLookUp(block.ean)
    }

    // What the lookup found fills what is empty; nothing written by the person is replaced.
    function found(ean, text) {
        if (!block.lookingUp || ean !== block.ean)
            return
        block.lookingUp = false
        const f = JSON.parse(text)
        if (f.error || f.none) {
            block.lookedUp = f.error || f.line
            // Nothing found for a product with no name yet: its name is to be typed, the field ready
            // for it; one that has its name keeps its title as it is (review 103, R103-23).
            if (f.none && String(block.shown ? block.shown.name || "" : "").trim() === "")
                block.nameWanted()
            return
        }
        block.lookedUp = block.sioul.textWith("supplies-look-up-found", "source", f.source)
        if (block.shown === null)
            return
        const change = {}
        if (String(block.shown.name || "").trim() === "" && f.name)
            change.name = f.name
        if (String(block.shown.packaging || "").trim() === "" && f.packaging)
            change.packaging = f.packaging
        if ((block.shown.picture || "") === "" && f.picture)
            change.picture = f.picture
        if (Object.keys(change).length > 0)
            block.act("save", { change: change })
    }

    // « Comparer »: the browser on a web search for the EAN (Settings ▸ Supplies says which).
    function compare() {
        if (block.ean !== "" && !block.medicine)
            block.act("compare", { ean: block.ean }, answer => {
                if ((answer.address || "") !== "")
                    Qt.openUrlExternally(answer.address)
            })
    }

    spacing: 4

    Label {
        objectName: "supplyProblem"
        visible: block.problem !== ""
        Layout.fillWidth: true
        text: block.problem
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: block.theme.warm
    }

    // ---------------------------------------------------------------- what a code says

    ColumnLayout {
        objectName: "supplyFromCode"
        visible: block.reading !== null && (block.codeLot || block.codeLink || block.codeNote)
        Layout.fillWidth: true
        spacing: 4

        DetailHead {
            theme: block.theme
            text: block.sioul.text("supplies-card-code")
        }
        CopyText {
            sioul: block.sioul
            theme: block.theme
            activeFocusOnTab: false
            copyButton: false
            Layout.fillWidth: true
            text: block.reading ? block.reading.line : ""
            wrapMode: TextEdit.Wrap
            color: block.theme.text
        }
        Flow {
            Layout.fillWidth: true
            spacing: 6

            Button {
                objectName: "supplyCodeItem"
                visible: block.codeLot
                // A lot is the place for an expiry: said so when the code holds one or a batch.
                text: block.reading && (block.reading.reading.expiry !== "" || block.reading.reading.batch !== "") ? block.sioul.text("supplies-code-add-item-with") : block.sioul.text("supplies-code-add-item")
                highlighted: true
                onClicked: block.itemFromCode()
            }
            Button {
                objectName: "supplyCodeLink"
                visible: block.codeLink
                text: block.sioul.text("supplies-code-keep-link")
                onClicked: {
                    block.fieldAsked("link", block.reading.reading.link)
                    block.reading = null
                }
            }
            Button {
                objectName: "supplyCodeNote"
                visible: block.codeNote
                text: block.sioul.text("supplies-code-keep-note")
                onClicked: {
                    block.fieldAsked("note", block.reading.reading.text)
                    block.reading = null
                }
            }
            Button {
                objectName: "supplyCodeLeave"
                flat: true
                text: block.sioul.text("supplies-code-leave")
                onClicked: block.reading = null
            }
        }
    }

    // ---------------------------------------------------------------- in stock

    DetailHead {
        visible: block.shown !== null
        theme: block.theme
        text: block.sioul.text("supplies-card-stock")
    }
    Label {
        objectName: "supplyStock"
        visible: block.shown !== null
        Layout.fillWidth: true
        text: block.shown ? block.shown.stock_text : ""
        textFormat: Text.PlainText
        font.pixelSize: 22
        color: block.theme.text
    }
    CopyText {
        sioul: block.sioul
        theme: block.theme
        activeFocusOnTab: false
        copyButton: false
        visible: block.shown !== null && (block.shown.line || "") !== ""
        Layout.fillWidth: true
        text: block.shown ? block.shown.line : ""
        wrapMode: TextEdit.Wrap
        color: block.theme.muted
    }
    // A stock under zero, said as it is: counting again sets it right.
    Label {
        visible: block.shown !== null && block.shown.under_zero === true
        Layout.fillWidth: true
        text: block.sioul.text("supplies-under-zero")
        wrapMode: Text.Wrap
        color: block.theme.muted
    }
    // A task to resupply done elsewhere, its arrival not said: asked here, once.
    CopyText {
        sioul: block.sioul
        theme: block.theme
        activeFocusOnTab: false
        copyButton: false
        visible: block.shown !== null && block.shown.resupplied !== null && block.shown.resupplied !== undefined
        Layout.fillWidth: true
        text: block.shown && block.shown.resupplied ? block.sioul.textArgs("supplies-resupplied", JSON.stringify({ title: block.shown.resupplied.title, day: block.shown.resupplied.day })) : ""
        wrapMode: TextEdit.Wrap
        color: block.theme.text
    }
    Flow {
        visible: block.shown !== null
        Layout.fillWidth: true
        spacing: 6

        Button {
            objectName: "supplyReceived"
            text: block.sioul.text("supplies-received")
            onClicked: block.ask("received")
        }
        Button {
            objectName: "supplyCountAgain"
            text: block.sioul.text("supplies-count-again")
            onClicked: block.ask("count")
        }
        Button {
            objectName: "supplyArrived"
            visible: block.shown !== null && block.shown.resupplied !== null && block.shown.resupplied !== undefined
            text: block.sioul.text("supplies-arrived-title")
            onClicked: block.ask("arrived")
        }
    }
    // The number asked in place.
    RowLayout {
        visible: block.asking !== ""
        Layout.fillWidth: true
        spacing: 6

        Label {
            Layout.fillWidth: true
            text: block.asking === "count" ? block.sioul.text("supplies-count-ask") : block.sioul.text("supplies-received-ask")
            wrapMode: Text.Wrap
            color: block.theme.muted
        }
        TextField {
            id: movedField

            objectName: "supplyMovedField"
            Layout.preferredWidth: 90
            inputMethodHints: Qt.ImhFormattedNumbersOnly
            horizontalAlignment: Text.AlignRight
            onAccepted: block.moved()
        }
        Button {
            objectName: "supplyMovedOk"
            text: block.sioul.text("ui-ok")
            highlighted: true
            onClicked: block.moved()
        }
    }
    // A new lot's expiry and batch, when known (a code fills them).
    GridLayout {
        visible: block.asking === "received"
        Layout.fillWidth: true
        columns: block.narrow ? 1 : 2
        columnSpacing: 10
        rowSpacing: 6

        Label {
            text: block.sioul.text("supplies-item-expiry")
            color: block.theme.muted
        }
        DateField {
            id: itemExpiry

            objectName: "supplyItemExpiry"
            Layout.fillWidth: true
            theme: block.theme
            sioul: block.sioul
            pickLabel: block.sioul.text("supplies-item-expiry")
        }
        Label {
            text: block.sioul.text("supplies-item-batch-label")
            color: block.theme.muted
        }
        TextField {
            id: itemBatch

            objectName: "supplyItemBatch"
            Layout.fillWidth: true
            placeholderText: block.sioul.text("supplies-field-optional")
        }
    }

    // ---------------------------------------------------------------- its lots

    ColumnLayout {
        objectName: "supplyItems"
        visible: block.shown !== null && ((block.shown.items || []).length > 0 || (block.shown.used_up || []).length > 0)
        Layout.fillWidth: true
        spacing: 4

        DetailHead {
            theme: block.theme
            text: block.sioul.text("supplies-card-items")
        }
        Repeater {
            model: block.shown ? (block.shown.items || []).concat(block.usedUpShown ? block.shown.used_up || [] : []) : []

            delegate: ColumnLayout {
                id: lot

                required property var modelData
                readonly property bool opened: block.itemsOpen[lot.modelData.id] === true

                Layout.fillWidth: true
                spacing: 4

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    CopyText {
                        sioul: block.sioul
                        theme: block.theme
                        activeFocusOnTab: false
                        copyButton: false
                        Layout.fillWidth: true
                        text: lot.modelData.line
                        wrapMode: TextEdit.Wrap
                        color: lot.modelData.quantity > 0 ? block.theme.text : block.theme.muted
                    }
                    Button {
                        objectName: "supplyLotDetails:" + lot.modelData.id
                        flat: true
                        text: lot.opened ? block.sioul.text("supplies-item-less") : block.sioul.text("supplies-item-details")
                        onClicked: block.toggleItem(lot.modelData.id)
                    }
                }
                GridLayout {
                    visible: lot.opened
                    Layout.fillWidth: true
                    Layout.leftMargin: 12
                    columns: block.narrow ? 1 : 2
                    columnSpacing: 10
                    rowSpacing: 6

                    Label {
                        text: block.sioul.text("supplies-item-in-label")
                        color: block.theme.muted
                    }
                    DateField {
                        Layout.fillWidth: true
                        theme: block.theme
                        sioul: block.sioul
                        date: lot.modelData.came_in
                        pickLabel: block.sioul.text("supplies-item-in-label")
                        onEdited: block.itemChange(lot.modelData.id, "in", date)
                    }
                    Label {
                        text: block.sioul.text("supplies-item-expiry")
                        color: block.theme.muted
                    }
                    DateField {
                        objectName: "supplyLotExpiry:" + lot.modelData.id
                        Layout.fillWidth: true
                        theme: block.theme
                        sioul: block.sioul
                        date: lot.modelData.expiry
                        pickLabel: block.sioul.text("supplies-item-expiry")
                        onEdited: block.itemChange(lot.modelData.id, "expiry", date)
                    }
                    Label {
                        text: block.sioul.text("supplies-item-batch-label")
                        color: block.theme.muted
                    }
                    TextField {
                        objectName: "supplyLotBatch:" + lot.modelData.id
                        Layout.fillWidth: true
                        text: lot.modelData.batch
                        onEditingFinished: {
                            if (text !== lot.modelData.batch)
                                block.itemChange(lot.modelData.id, "batch", text)
                        }
                    }
                    Label {
                        text: block.sioul.text("supplies-item-order")
                        color: block.theme.muted
                    }
                    TextField {
                        objectName: "supplyLotOrder:" + lot.modelData.id
                        Layout.fillWidth: true
                        text: lot.modelData.order
                        placeholderText: block.sioul.text("supplies-item-order-hint")
                        onEditingFinished: {
                            if (text !== lot.modelData.order)
                                block.itemChange(lot.modelData.id, "order", text)
                        }
                    }
                    Label {
                        text: block.sioul.text("supplies-item-order-mail")
                        color: block.theme.muted
                    }
                    Flow {
                        Layout.fillWidth: true
                        spacing: 4

                        Button {
                            visible: lot.modelData.order_mail !== ""
                            flat: true
                            text: block.theme.plain(lot.modelData.order_mail_title !== "" ? lot.modelData.order_mail_title : block.sioul.text("supplies-item-order-mail-one"))
                            onClicked: {
                                if (block.window)
                                    block.window.openThing({ kind: "mail", uri: lot.modelData.order_mail, title: lot.modelData.order_mail_title })
                            }
                        }
                        Button {
                            objectName: "supplyLotMail:" + lot.modelData.id
                            flat: true
                            text: lot.modelData.order_mail === "" ? block.sioul.text("supplies-item-order-mail-choose") : block.sioul.text("supplies-item-order-mail-other")
                            onClicked: block.chooseMail(lot.modelData.id)
                        }
                        Button {
                            visible: lot.modelData.order_mail !== ""
                            flat: true
                            text: block.sioul.text("supplies-item-order-mail-off")
                            onClicked: block.itemChange(lot.modelData.id, "order_mail", "")
                        }
                    }
                    // Counted again, this lot alone: the supply's total follows.
                    Label {
                        text: block.sioul.text("supplies-item-count-label")
                        color: block.theme.muted
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6

                        TextField {
                            id: lotCount

                            objectName: "supplyLotCount:" + lot.modelData.id
                            Layout.preferredWidth: 90
                            inputMethodHints: Qt.ImhFormattedNumbersOnly
                            horizontalAlignment: Text.AlignRight
                            placeholderText: block.theme.plain(lot.modelData.quantity_text)
                            onAccepted: block.countItem(lot.modelData.id, lotCount.text)
                        }
                        Button {
                            text: block.sioul.text("supplies-item-count")
                            onClicked: block.countItem(lot.modelData.id, lotCount.text)
                        }
                    }
                }
            }
        }
        Button {
            objectName: "supplyUsedUp"
            visible: block.shown !== null && (block.shown.used_up || []).length > 0
            flat: true
            text: block.usedUpShown ? block.sioul.text("supplies-items-used-up-hide") : block.sioul.textArgs("supplies-items-used-up", JSON.stringify({ n: block.shown ? (block.shown.used_up || []).length : 0 }))
            onClicked: block.usedUpShown = !block.usedUpShown
        }
    }

    // ---------------------------------------------------------------- planned

    // The open tasks that will use it, and its task to resupply: a flat list of links, only when
    // there is one (a card shows what a thing has).
    ColumnLayout {
        objectName: "supplyPlanned"
        visible: block.shown !== null && ((block.shown.planned_tasks || []).length > 0 || !!block.shown.resupply)
        Layout.fillWidth: true
        spacing: 2

        DetailHead {
            theme: block.theme
            text: block.sioul.text("supplies-card-planned")
        }
        Repeater {
            model: block.shown ? block.shown.planned_tasks || [] : []

            delegate: Button {
                required property var modelData

                Layout.fillWidth: true
                flat: true
                text: block.theme.plain(modelData.title + " · " + modelData.quantity)
                onClicked: {
                    if (block.window)
                        block.window.openTask(modelData.uid)
                }
            }
        }
        Button {
            visible: block.shown !== null && !!block.shown.resupply
            Layout.fillWidth: true
            flat: true
            text: block.shown && block.shown.resupply ? block.theme.plain(block.shown.resupply.title) : ""
            onClicked: {
                if (block.window)
                    block.window.openTask(block.shown.resupply.uid)
            }
        }
    }

    // ---------------------------------------------------------------- history

    // Its movements, newest first, each saying why; the whole of it one press away.
    ColumnLayout {
        objectName: "supplyHistory"
        visible: block.shown !== null && (block.shown.history || []).length > 0
        Layout.fillWidth: true
        spacing: 2

        DetailHead {
            theme: block.theme
            text: block.sioul.text("supplies-card-history")
        }
        Repeater {
            model: block.shown ? (block.historyAll ? block.shown.history || [] : (block.shown.history || []).slice(0, block.historyShort)) : []

            delegate: ColumnLayout {
                id: line

                required property var modelData

                Layout.fillWidth: true
                spacing: 0

                CopyText {
                    sioul: block.sioul
                    theme: block.theme
                    activeFocusOnTab: false
                    copyButton: false
                    Layout.fillWidth: true
                    text: line.modelData.when + " · " + line.modelData.line + " → " + line.modelData.after
                    wrapMode: TextEdit.Wrap
                    color: block.theme.text
                }
                Button {
                    visible: line.modelData.task !== "" && line.modelData.task_title !== ""
                    flat: true
                    font.pixelSize: 12
                    text: block.theme.plain(line.modelData.task_title)
                    onClicked: {
                        if (block.window)
                            block.window.openTask(line.modelData.task)
                    }
                }
            }
        }
        Button {
            objectName: "supplyHistoryAll"
            visible: block.shown !== null && !block.historyAll && (block.shown.history || []).length > block.historyShort
            flat: true
            text: block.sioul.text("supplies-history-all")
            onClicked: block.historyAll = true
        }
    }

    // ---------------------------------------------------------------- its foot

    // « Chercher » and « Comparer » once it has an EAN, each only on a press, never for a
    // medicine's; « Archiver »; a field for every supply, asked in place.
    Flow {
        visible: block.shown !== null
        Layout.fillWidth: true
        Layout.topMargin: block.theme.cardHeadGap
        spacing: 4

        Button {
            objectName: "supplyLookUp"
            visible: block.ean !== "" && !block.medicine
            flat: true
            enabled: !block.lookingUp
            text: block.lookingUp ? block.sioul.text("supplies-look-up-asking") : block.sioul.text("supplies-look-up")
            icon.name: "edit-find"
            icon.color: block.theme.text
            ToolTip.visible: hovered
            ToolTip.delay: 300
            ToolTip.text: block.sioul.text("supplies-look-up-help")
            onClicked: block.lookUp()
        }
        Button {
            objectName: "supplyCompare"
            visible: block.ean !== "" && !block.medicine
            flat: true
            text: block.sioul.text("supplies-compare")
            icon.name: "internet-web-browser"
            icon.color: block.theme.text
            onClicked: block.compare()
        }
        Button {
            objectName: "supplyArchive"
            flat: true
            text: block.shown && block.shown.archived ? block.sioul.text("supplies-unarchive") : block.sioul.text("supplies-archive")
            icon.name: "archive-insert"
            icon.color: block.theme.text
            onClicked: block.archive()
        }
        Button {
            objectName: "supplyFieldAdd"
            flat: true
            text: block.sioul.text("supplies-field-add")
            icon.name: "list-add"
            icon.color: block.theme.text
            onClicked: {
                block.addingField = !block.addingField
                if (block.addingField)
                    newFieldName.forceActiveFocus()
            }
        }
    }
    CopyText {
        sioul: block.sioul
        theme: block.theme
        activeFocusOnTab: false
        copyButton: false
        visible: block.lookedUp !== ""
        Layout.fillWidth: true
        text: block.lookedUp
        wrapMode: TextEdit.Wrap
        color: block.theme.muted
    }
    // A field for every supply: its name and its type, and the fields there with their ✕
    // (taken off, a field hides; what was written in it stays).
    RowLayout {
        visible: block.addingField
        Layout.fillWidth: true
        spacing: 6

        TextField {
            id: newFieldName

            objectName: "supplyFieldName"
            Layout.fillWidth: true
            placeholderText: block.sioul.text("supplies-field-add-name")
            onAccepted: block.addField()
        }
        PlainComboBox {
            id: newFieldType

            readonly property var types: ["line", "text", "number", "amount", "day", "choice", "yes-no"]

            Layout.maximumWidth: block.narrow ? 120 : 200
            model: newFieldType.types.map(t => block.sioul.text("supplies-field-type-" + t))
        }
        Button {
            objectName: "supplyFieldOk"
            text: block.sioul.text("ui-ok")
            highlighted: true
            onClicked: block.addField()
        }
    }
    Repeater {
        model: block.addingField && block.shown ? block.shown.field_defs || [] : []

        delegate: RowLayout {
            id: own

            required property var modelData

            Layout.fillWidth: true
            spacing: 6

            Label {
                Layout.fillWidth: true
                text: own.modelData.name
                textFormat: Text.PlainText
                elide: Text.ElideRight
                color: block.theme.muted
            }
            ToolButton {
                objectName: "supplyFieldRemove:" + own.modelData.id
                icon.name: "edit-delete-remove"
                icon.color: block.theme.muted
                display: AbstractButton.IconOnly
                ToolTip.visible: hovered
                ToolTip.text: block.sioul.text("supplies-field-remove")
                Accessible.name: ToolTip.text
                onClicked: block.removeField(own.modelData.id)
            }
        }
    }

    // A lot's order mail, chosen among your mail: « Lier à… » choosing, tying nothing.
    Later {
        id: mailPicker

        sourceComponent: Component {
            LinkPicker {
                property string chosenFor: ""

                sioul: block.sioul
                theme: block.theme
                chooseOnly: true
                onChosen: item => block.itemChange(chosenFor, "order_mail", item.uri)
            }
        }
    }

    Connections {
        target: block.sioul
        ignoreUnknownSignals: true

        function onThingWritten(token, answer) {
            block.heard(token, answer)
        }
        // « Chercher » answered.
        function onSupplyFound(ean, found) {
            block.found(ean, found)
        }
        // A supply changed here or on another device, a task done or planned: shown at once.
        function onSuppliesChanged() {
            block.reload()
        }
        function onTasksChanged() {
            block.reload()
        }
    }
}

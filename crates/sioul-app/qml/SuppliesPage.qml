// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Supplies (docs/supplies.md): what is used up or sold, and what is left of
// it. Its calm view first: the supplies of what now is for, by category, one
// line each (its name, what is free, "4 planned" when some is, and the quiet
// words "low" or "none left"); every supply one tab away, whatever the hour,
// with its stock, its threshold and its prices; the archived folded under
// them. No colour of alarm, no count of what is low. A press opens the
// supply's side card (ThingCard.qml, its stock, lots and history in
// SupplyBlock.qml); ⚙ says where its tasks to resupply go. « Lire un code »
// opens the product the code names, or a new one filled with what it says.
// « Inventaire », the third tab, is the same supplies as a table, every field
// a cell (SuppliesTable.qml), its columns kept on this device; it alone takes
// the page's whole width, the boxes read to come in together over it
// (BoxesRead.qml), which the other tabs say in one line. Domaine, Catégorie and the search are the three
// tabs': « Pour maintenant » shows, of what the hours bring, what they keep.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Item {
    id: page

    required property var sioul
    required property var theme
    required property var window

    // The page's ⚙, open at one of its settings (the palette, SettingDoor.qml), or closed.
    function openSettings(open, key) {
        suppliesSettings.show(open)
        if (open && key)
            Qt.callLater(() => suppliesSettings.scrollTo(key))
    }

    property var shown: ({ store: false, problem: "", keeps: false, calm: [], all: [], archived: [], elsewhere: 0, categories: [], projects: [] })
    // The calm view ("now", the default), every supply ("all"), or the inventory's table ("inventory").
    property string tab: "now"
    // What the head shows, kept on this device (`viewdisplay`): the domains ticked (`areas`, null
    // for every one), « Selon vos heures » (`hours`), the inventory's columns (`columns`, none for the usual ones).
    property var display: ({ areas: null, hours: false, columns: [] })
    readonly property var columns: page.display.columns || []
    // The domains shown; null: every one.
    readonly property var areas: page.display.hours === true ? (page.shown.now_areas || "").split("+") : page.display.areas || null
    // The fields a person made for every supply, read once the inventory opens: [{id, name}].
    property var ownFields: []
    // The inventory's table, made the first time its tab opens, then kept.
    property bool inventoryMade: false
    // « Pas encore comptés »: the inventory shows the supplies with no count dated today.
    property bool uncountedOnly: false
    // The archived, unfolded under the full view.
    property bool archivedShown: false
    // Let go after a while unseen (PageKeeper.qml): made again at the tab it showed, with its
    // words searched, its categories ticked and its place, held in the keeper's memory (never
    // written).
    function keptState() {
        return { tab: page.tab, archived: page.archivedShown, uncounted: page.uncountedOnly, query: page.query, categories: page.categories, scroll: suppliesScroll.place() }
    }
    function restoreState(state) {
        if (!state)
            return
        page.tab = state.tab || "now"
        page.archivedShown = state.archived === true
        page.uncountedOnly = state.uncounted === true
        page.query = state.query || ""
        page.categories = state.categories || []
        suppliesScroll.restore(state.scroll)
    }
    KeptScroll {
        id: suppliesScroll

        sioul: page.sioul
        writes: false
        view: scroll
    }
    // A narrow screen (a phone): a supply's numbers under its name.
    readonly property bool narrow: page.width < 560
    // Where the inventory stacks its cells: there, and where its words are so large that the
    // columns beside the name would hold none whole.
    readonly property bool tableNarrow: page.narrow || page.width < 45 * digit.advanceWidth
    Label {
        id: probe

        visible: false
    }
    TextMetrics {
        id: digit

        font: probe.font
        text: "0"
    }
    // The supplies of the tab shown, by category.
    // The words searched and the categories ticked in the head; none ticked: every one.
    property string query: ""
    // The heading of the supplies without a category: no category of theirs.
    readonly property string noCategory: page.sioul.text("supplies-no-category")
    property var categories: []
    readonly property var groups: page.kept(page.tab === "now" ? page.shown.calm : page.shown.all)
    // How many of those the filters keep are for another time than now.
    readonly property int elsewhere: page.tab === "now" ? page.count(page.kept(page.shown.all)) - page.count(page.groups) : 0

    // Supplies the inventory shows beside those the filters keep, by id: their code was read there.
    // Until something else is chosen in the head.
    property var besides: []
    readonly property string filtersSaid: JSON.stringify([page.tab, page.display.areas, page.display.hours, page.query, page.categories, page.uncountedOnly])
    onFiltersSaidChanged: page.besides = []
    // Every supply that has a code, the archived too: what a code read in the inventory is looked for in.
    readonly property var known: (page.shown.all || []).reduce((all, g) => all.concat(g.supplies), []).concat(page.shown.archived || []).filter(r => (r.ean || "") !== "").map(r => ({ id: r.id, name: r.name, ean: r.ean, archived: r.archived === true }))
    // A code of a supply that is not in the table: shown there beside the others; one archived
    // opens on its card, which brings it back.
    function showHidden(supply) {
        if (supply.archived)
            page.open(supply.id)
        else
            page.besides = page.besides.concat([supply.id])
        page.sioul.status = page.sioul.textWith(supply.archived ? "supplies-code-archived" : "supplies-code-outside", "name", supply.name)
    }

    // The groups with the supplies the search and the filters keep.
    function kept(groups) {
        return (groups || []).map(g => Object.assign({}, g, { supplies: g.supplies.filter(r => page.besides.indexOf(r.id) >= 0 || (page.categories.length === 0 || page.categories.indexOf(g.category) >= 0) && page.named(r) && page.inAreas(r) && !(page.tab === "inventory" && page.uncountedOnly && r.counted_today === true)) })).filter(g => g.supplies.length > 0)
    }
    function count(groups) {
        return groups.reduce((all, g) => all + g.supplies.length, 0)
    }
    // A supply whose domain is unsaid shows whatever is ticked: it is never hidden.
    function inAreas(row) {
        return page.areas === null || (row.area || "") === "" || row.area.split("+").some(a => page.areas.indexOf(a) >= 0)
    }

    function named(row) {
        const fold = text => (text || "").normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase()
        const words = fold(page.query).split(/\s+/).filter(w => w !== "")
        return words.every(w => fold(row.name).indexOf(w) >= 0)
    }
    function reload() {
        suppliesPlace.keep(() => {
            page.shown = JSON.parse(page.sioul.suppliesPage())
        })
    }

    function readDisplay() {
        page.display = JSON.parse(page.sioul.viewDisplay("supplies") || "{}")
    }

    // Something chosen in the head: kept on this device, the view's other choices as they are.
    function choose(change) {
        const kept = Object.assign(JSON.parse(page.sioul.viewDisplay("supplies") || "{}"), change)
        page.display = kept
        page.sioul.setViewDisplay("supplies", JSON.stringify(kept))
    }

    // Columns as the table shows them: none when they are the usual ones, so that a later one
    // shown from the start comes too.
    function ordered(ids) {
        const usual = inventory.made ? inventory.made.usualColumns.filter(f => f !== "name") : []
        return ids.length === usual.length && ids.every(id => usual.indexOf(id) >= 0) ? [] : ids
    }

    // « Colonnes », opened from the table itself.
    function chooseColumns(under) {
        columnsDrop.unfoldOrFold(under)
    }

    // A cell reached by a key kept in the view, under the table's head.
    function showCell(item) {
        const flick = scroll.contentItem
        const top = item.mapToItem(flick.contentItem, 0, 0).y
        const over = page.tableNarrow || !inventory.made ? 40 : inventory.made.headHeight + 8
        let y = flick.contentY
        if (top - over < y)
            y = top - over
        else if (top + item.height + 24 > y + flick.height)
            y = top + item.height + 24 - flick.height
        flick.contentY = Math.max(0, Math.min(y, Math.max(0, flick.contentHeight - flick.height)))
    }

    onTabChanged: {
        if (page.tab === "inventory") {
            page.inventoryMade = true
            page.ownFields = JSON.parse(page.sioul.supplyFields() || "[]")
        }
    }

    // A supply's side card, by its id.
    function open(id) {
        page.window.openCard({ kind: "supply", itemId: id })
    }

    // "Read a code": the camera on a phone; `camera` shows its card so anywhere (the tour's picture).
    function readCode(camera, several) {
        const scan = codeScan.now()
        if (camera)
            scan.camera = true
        scan.begin(several === true)
    }
    // Several boxes: on a phone the camera at once, on a computer the field for a hand scanner
    // and the images, over the inventory.
    function readBoxes() {
        page.tab = "inventory"
        boxesRead.opened = true
        if (Qt.platform.os === "android")
            page.readCode(false, true)
    }
    function boxesFrom(codes) {
        page.tab = "inventory"
        boxesRead.add(codes)
    }

    // A code read from the page, read by the forms' thread (`supplyAct("code-read")`,
    // `supplies::code_read`): the product with its EAN, its side card opened with what the code
    // says (its block offers a lot of it); else a new product's card, filled with its EAN, its
    // count, a link or a text (`newFromCode`). `lookUp`: the person asked to look it up too.
    // A medicine's code no supply has (`which`, while Health is on) is never a new product: asked
    // once which medicine it is (BoxWhich.qml), then its supply tied or made (`box-new`).
    property var codeAsked: ({})
    // Let go after a while unseen (PageKeeper.qml): never while a code read waits for its answer.
    // Nor while words typed in the inventory wait to be written.
    readonly property bool keepMade: Object.keys(page.codeAsked).length > 0 || (inventory.made !== null && (inventory.made.typedRows > 0 || inventory.made.lost.length > 0))
    property int codes: 0
    function fromCode(codes, lookUp) {
        page.codes += 1
        const token = "supplies-code " + Date.now() + " " + page.codes
        const asked = Object.assign({}, page.codeAsked)
        asked[token] = { lookUp: lookUp === true, codes: codes }
        page.codeAsked = asked
        page.sioul.supplyAct(token, "code-read", JSON.stringify({ id: "", codes: codes }))
    }
    // A medicine's code typed in the inventory: asked as one scanned is; with Health off, the
    // inventory's last row begins with it, as with any product's.
    function typedMedicine(code) {
        page.codes += 1
        const token = "supplies-code " + Date.now() + " " + page.codes
        const asked = Object.assign({}, page.codeAsked)
        const codes = [{ text: code, raw: code, symbology: "", format: "", gs1: false }]
        asked[token] = { lookUp: false, codes: codes, typed: code }
        page.codeAsked = asked
        page.sioul.supplyAct(token, "code-read", JSON.stringify({ id: "", codes: codes }))
    }
    function boxIs(codes, read, medicine, name) {
        page.codes += 1
        const token = "supplies-code " + Date.now() + " " + page.codes
        const asked = Object.assign({}, page.codeAsked)
        asked[token] = { box: true, read: read }
        page.codeAsked = asked
        page.sioul.supplyAct(token, "box-new", JSON.stringify({ id: "", codes: codes, medicine: medicine, name: name }))
    }
    function codeHeard(token, text) {
        if (!Object.prototype.hasOwnProperty.call(page.codeAsked, token))
            return
        const was = page.codeAsked[token]
        const asked = Object.assign({}, page.codeAsked)
        delete asked[token]
        page.codeAsked = asked
        const answer = JSON.parse(text || "{}")
        if (was.box === true) {
            if ((answer.problem || "") !== "")
                page.sioul.status = answer.problem
            else if ((answer.id || "") !== "")
                page.window.openCard({ kind: "supply", itemId: answer.id, title: answer.title || "", code: { read: was.read, lookUp: false } })
            return
        }
        const read = answer.read || null
        if ((answer.problem || "") !== "" || read === null || read.nothing) {
            page.sioul.status = (answer.problem || "") !== "" ? answer.problem : page.sioul.text("supplies-code-none")
            return
        }
        // A product Sioul knows opens as it is, nothing asked; one it does not know is looked up
        // once made, when its code may be (the scan's « Use it » is the press).
        if (read.product !== null && read.product !== undefined)
            page.window.openCard({ kind: "supply", itemId: read.product.id, title: read.product.title, code: { read: read, lookUp: false } })
        else if (Array.isArray(read.which))
            boxWhich.now().ask(was.codes, read)
        else if (was.typed !== undefined && inventory.made !== null)
            inventory.made.beginWith(was.typed)
        else
            page.newFromCode(read, was.lookUp)
    }
    // A new product from a code: its EAN, its count as its first count, with that first lot's
    // expiry and batch when the code holds them (written once, as one lot, when it is made:
    // review 85 R85-1), a link or a text as its own; the lookup asked made once it is made.
    function newFromCode(read, lookUp) {
        const r = read.reading
        const fill = {}
        if (r.gtin !== "")
            fill.ean = r.gtin
        if (read.count !== "")
            fill.stock = read.count
        if (r.expiry !== "")
            fill.expiry = r.expiry
        if (r.batch !== "")
            fill.batch = r.batch
        if (r.kind === "link" && r.gtin === "")
            fill.link = r.link
        else if (r.kind === "text")
            fill.note = r.text
        const code = lookUp === true ? { read: read, lookUp: true, made: true } : null
        page.window.cardHost.startNew("supply", fill, false, code)
    }

    // What the head shows as this device keeps it: an agent may have changed it since.
    function readKept() {
        page.readDisplay()
        if (typeof page.sioul.reloadViewDisplays === "function")
            page.sioul.reloadViewDisplays()
    }
    onVisibleChanged: {
        if (visible) {
            page.readKept()
            page.reload()
            boxesRead.reload()
        }
    }
    Component.onCompleted: {
        page.readKept()
        page.reload()
    }

    // A supply changed here or on another device, a task done or planned: shown at once.
    Connections {
        target: page.sioul

        function onSuppliesChanged() {
            if (page.visible) {
                page.reload()
                boxesRead.reload()
            }
        }

        function onTasksChanged() {
            if (page.visible)
                page.reload()
        }

        function onViewDisplaysChanged() {
            page.readDisplay()
        }

        function onThingWritten(token, answer) {
            page.codeHeard(token, answer)
        }
    }

    // A supply changed: the page keeps its place (ListPlace.qml).
    ListPlace {
        id: suppliesPlace

        view: scroll
    }

    ScrollView {
        id: scroll

        objectName: "suppliesScroll"
        anchors.fill: parent
        anchors.margins: page.theme.gap
        contentWidth: availableWidth
        clip: true

        PageColumn {
            theme: page.theme
            room: scroll.availableWidth
            // A table takes the whole width; the lists keep a legible one.
            wide: page.tab === "inventory" && page.shown.keeps || boxesRead.visible
            spacing: 8

            // The one head (ViewHead.qml): the tabs, « Lire un code », ⚙ at their right;
            // then the search, Domaine and Catégorie, on every tab. No title
            // (the rail names the page), no « Nouvelle fourniture » (« Nouveau » makes one).
            ViewHead {
                id: head

                objectName: "suppliesHead"
                Layout.fillWidth: true
                sioul: page.sioul
                theme: page.theme
                manual: "supplies#in-short"
                manualAbout: page.sioul.text("ui-supplies")
                tools: page.shown.keeps
                searchText: page.query
                filtersSet: (page.categories.length > 0 ? 1 : 0) + (page.areas !== null ? 1 : 0)
                onSearched: words => page.query = words
                onNewAsked: page.window.showNewMenu(head.toolsLine)
                onShowAll: {
                    page.categories = []
                    page.choose({ areas: null, hours: false })
                }
                tabs: Tabs {
                    id: suppliesTabs

                    objectName: "suppliesTabs"
                    visible: page.shown.keeps
                    theme: page.theme
                    name: page.sioul.text("ui-supplies")
                    model: [{ id: "now", text: page.sioul.text("supplies-tab-now") }, { id: "all", text: page.sioul.text("supplies-tab-all") }, { id: "inventory", text: page.sioul.text("supplies-tab-inventory") }]
                    current: page.tab
                    onChosen: id => page.tab = id
                }
                // A product found or made from its barcode or QR code: the page's one action in words.
                actions: Button {
                    objectName: "suppliesReadCode"
                    enabled: page.shown.store
                    text: page.sioul.text("supplies-code-read")
                    icon.name: "view-barcode-qr"
                    icon.color: page.theme.text
                    display: page.narrow ? AbstractButton.IconOnly : AbstractButton.TextBesideIcon
                    Accessible.name: text
                    onClicked: page.readCode(false)
                }
                // Where the tasks to resupply go (`supplies.list`).
                settings: SettingsButton {
                    id: suppliesSettings

                    sioul: page.sioul
                    theme: page.theme
                    view: "supplies"
                }

                AreaDrop {
                    objectName: "suppliesAreas"
                    sioul: page.sioul
                    theme: page.theme
                    shown: {
                        const shown = {}
                        for (const area of ["work", "admin", "household", "leisure"])
                            shown[area] = page.areas === null || page.areas.indexOf(area) >= 0
                        return shown
                    }
                    hours: page.display.hours === true
                    onTicked: areas => page.choose({ areas: areas === "work+admin+household+leisure" ? null : areas.split("+").filter(a => a !== ""), hours: false })
                    onHoursTicked: on => page.choose({ hours: on })
                }
                FilterDrop {
                    objectName: "suppliesCategories"
                    visible: (page.shown.all || []).length > 1 || page.tab === "inventory"
                    sioul: page.sioul
                    theme: page.theme
                    kind: "category"
                    // In the inventory: « Pas encore comptés », after a filet.
                    extras: page.tab === "inventory" ? [{ id: "uncounted", text: page.sioul.text("supplies-not-counted"), checked: page.uncountedOnly }] : []
                    extraShown: page.tab === "inventory" && page.uncountedOnly ? page.sioul.text("supplies-not-counted") : ""
                    onExtraToggled: (id, on) => {
                        if (id === "uncounted")
                            page.uncountedOnly = on
                    }
                    name: page.sioul.text("view-filter-category")
                    options: (page.shown.all || []).map(g => ({ id: g.category, text: g.category }))
                    chosen: page.categories.length > 0 ? page.categories : (page.shown.all || []).map(g => g.category)
                    usual: (page.shown.all || []).map(g => g.category)
                    onPicked: ids => page.categories = ids.length === (page.shown.all || []).length ? [] : ids
                }
                // The inventory's columns: every field of a supply, the person's own among them (a filter: square).
                FilterDrop {
                    id: columnsDrop

                    objectName: "inventoryColumns"
                    visible: page.tab === "inventory"
                    sioul: page.sioul
                    theme: page.theme
                    kind: "columns"
                    name: page.sioul.text("supplies-columns")
                    options: inventory.made ? inventory.made.allColumns.filter(c => c.field !== "name").map(c => ({ id: c.field, text: c.word })) : []
                    chosen: inventory.made ? inventory.made.shownColumns.map(c => c.field).filter(f => f !== "name") : []
                    usual: inventory.made ? inventory.made.usualColumns.filter(f => f !== "name") : []
                    onPicked: ids => page.choose({ columns: page.ordered(ids) })
                }
            }
            // What the page is for, while nothing is kept yet.
            RowLayout {
                visible: !page.shown.keeps
                Layout.fillWidth: true
                spacing: 4

                Label {
                    Layout.fillWidth: true
                    text: page.shown.store ? page.sioul.text("supplies-help-short") : page.sioul.text("error-no-store")
                    wrapMode: Text.Wrap
                    color: page.theme.muted
                }
                ManualButton {
                    sioul: page.sioul
                    theme: page.theme
                    about: page.sioul.text("ui-supplies")
                    notes: [page.shown.store ? { text: page.sioul.text("supplies-help") } : null]
                }
            }
            Label {
                visible: page.shown.problem !== ""
                Layout.fillWidth: true
                text: page.shown.problem
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: page.theme.warm
            }
            // Nothing for now, the full view one tab away; or nothing of what is searched and ticked.
            Label {
                objectName: "suppliesNoneNow"
                visible: page.shown.keeps && page.groups.length === 0
                Layout.fillWidth: true
                Layout.topMargin: 12
                text: page.sioul.text(page.tab === "now" && page.shown.calm.length === 0 ? "supplies-none-now" : "supplies-none-shown")
                wrapMode: Text.Wrap
                color: page.theme.muted
            }

            // The boxes read to come in together; on the other tabs, one line that leads to them.
            BoxesRead {
                id: boxesRead

                objectName: "suppliesBoxes"
                visible: page.shown.store && (page.tab === "inventory" || !page.shown.keeps) && (boxesRead.list.length > 0 || boxesRead.opened)
                Layout.fillWidth: true
                Layout.bottomMargin: 12
                sioul: page.sioul
                theme: page.theme
                known: page.known
                onReadAsked: page.readCode(false, true)
                onAdded: line => {
                    if (codeScan.form)
                        codeScan.form.line = line
                }
                onReached: item => page.showCell(item)
            }
            Button {
                objectName: "suppliesReadBoxes"
                visible: page.shown.store && !boxesRead.visible && (page.tab === "inventory" || !page.shown.keeps)
                text: page.sioul.text("boxes-several")
                icon.name: "view-barcode-qr"
                icon.color: page.theme.text
                onClicked: page.readBoxes()
            }
            Button {
                objectName: "suppliesBoxesWait"
                visible: page.shown.keeps && page.tab !== "inventory" && boxesRead.list.length > 0
                flat: true
                text: visible ? page.sioul.textCounted("boxes-wait", boxesRead.list.length) : ""
                onClicked: page.tab = "inventory"
            }

            // « Inventaire »: the table, made the first time the tab opens.
            Loader {
                id: inventory

                // What it holds, once made.
                readonly property var made: inventory.item

                objectName: "suppliesInventory"
                active: page.inventoryMade
                visible: page.tab === "inventory" && page.shown.keeps
                Layout.fillWidth: true
                sourceComponent: Component {
                    SuppliesTable {
                        sioul: page.sioul
                        theme: page.theme
                        window: page.window
                        groups: page.groups
                        columns: page.columns
                        ownFields: page.ownFields
                        narrow: page.tableNarrow
                        known: page.known
                        onMedicineCode: code => page.typedMedicine(code)
                        // The one domain ticked; several, or the hours', choose none for it.
                        freshArea: page.display.hours !== true && page.areas !== null && page.areas.length === 1 ? page.areas[0] : ""
                        freshCategory: page.categories.length === 1 && page.categories[0] !== page.noCategory ? page.categories[0] : ""
                        projects: page.shown.projects || []
                        above: Math.max(0, scroll.contentItem.contentY - inventory.y)
                        onColumnsAsked: item => page.chooseColumns(item)
                        onReached: item => page.showCell(item)
                        onHiddenAsked: supply => page.showHidden(supply)
                    }
                }
            }

            Repeater {
                model: page.tab === "inventory" ? [] : page.groups

                delegate: ColumnLayout {
                    id: group

                    required property var modelData
                    readonly property string placeKey: "category:" + group.modelData.category

                    Layout.fillWidth: true
                    Layout.topMargin: 12
                    spacing: 6

                    // The category as every list shows a tag (TagChip.qml, docs/looks.md):
                    // its icon and colour if given one, else the heading's own colour.
                    TagChip {
                        objectName: "supplyCategory"
                        theme: page.theme
                        kind: "supply"
                        name: group.modelData.category
                        framed: false
                        strong: true
                        pixelSize: 17
                        plain: page.theme.accent
                    }
                    Repeater {
                        model: group.modelData.supplies

                        delegate: Rectangle {
                            id: row

                            required property var modelData
                            readonly property string placeKey: row.modelData.id
                            // The full view says more: its stock, its threshold, its prices.
                            readonly property string more: page.tab === "all" ? [row.modelData.stock_text !== "" ? page.sioul.textWith("supplies-in-stock", "quantity", row.modelData.stock_text) : "", row.modelData.low_at !== "" ? page.sioul.textWith("supplies-low-at", "quantity", row.modelData.low_at) : "", row.modelData.buy !== "" ? page.sioul.textWith("supplies-buy-at", "price", row.modelData.buy) : "", row.modelData.sell !== "" ? page.sioul.textWith("supplies-sell-at", "price", row.modelData.sell) : ""].filter(t => t !== "").join(" · ") : ""

                            objectName: "supplyRow:" + row.modelData.id
                            Layout.fillWidth: true
                            implicitHeight: rowLayout.implicitHeight + 16
                            color: area.containsMouse ? page.theme.hover : page.theme.surface
                            border.color: page.theme.line
                            radius: 4
                            Accessible.role: Accessible.Button
                            Accessible.name: row.modelData.name + ", " + row.modelData.line

                            MouseArea {
                                id: area

                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: page.open(row.modelData.id)
                            }
                            // Its name, and what is free beside it; under it on a phone.
                            GridLayout {
                                id: rowLayout

                                anchors.fill: parent
                                anchors.margins: 8
                                columns: page.narrow ? 1 : 2
                                columnSpacing: 10
                                rowSpacing: 2

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 2

                                    Label {
                                        Layout.fillWidth: true
                                        text: row.modelData.name
                                        textFormat: Text.PlainText
                                        elide: Text.ElideRight
                                        color: page.theme.text
                                    }
                                    Label {
                                        visible: row.more !== ""
                                        Layout.fillWidth: true
                                        text: row.more
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        font.pixelSize: 12
                                        color: page.theme.muted
                                    }
                                }
                                Label {
                                    objectName: "supplyLine:" + row.modelData.id
                                    Layout.alignment: page.narrow ? Qt.AlignLeft : Qt.AlignRight
                                    text: row.modelData.line
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    font.pixelSize: 13
                                    color: page.theme.muted
                                }
                            }
                        }
                    }
                }
            }
            // The calm view: those for other times, one line, the full view one tab away.
            Label {
                objectName: "suppliesElsewhere"
                visible: page.tab === "now" && page.elsewhere > 0
                Layout.fillWidth: true
                Layout.topMargin: 12
                text: page.sioul.textCounted("supplies-elsewhere", page.elsewhere)
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: page.theme.muted
            }
            // The archived, folded under the full view, each with its card.
            BareButton {
                visible: page.tab === "all" && page.shown.archived.length > 0
                Layout.topMargin: 12
                flat: true
                text: (page.archivedShown ? "▾  " : "▸  ") + page.sioul.textCounted("supplies-archived", page.shown.archived.length)
                onClicked: page.archivedShown = !page.archivedShown
            }
            Repeater {
                model: page.tab === "all" && page.archivedShown ? page.shown.archived : []

                delegate: Button {
                    required property var modelData

                    objectName: "supplyArchived:" + modelData.id
                    Layout.fillWidth: true
                    flat: true
                    text: page.theme.plain(modelData.name)
                    onClicked: page.open(modelData.id)
                }
            }
        }
    }

    // Which medicine a box is, made the first time it is asked.
    Later {
        id: boxWhich

        sourceComponent: Component {
            BoxWhich {
                sioul: page.sioul
                theme: page.theme
                onChosenAs: (codes, read, medicine, name) => page.boxIs(codes, read, medicine, name)
            }
        }
    }
    Later {
        id: codeScan

        sourceComponent: Component {
            CodeScan {
                sioul: page.sioul
                theme: page.theme
                onRead: (codes, lookUp) => page.fromCode(codes, lookUp)
                takesAll: true
                onAll: codes => page.boxesFrom(codes)
            }
        }
    }
}

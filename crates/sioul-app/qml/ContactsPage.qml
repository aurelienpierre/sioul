// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Contacts, names first: the list is names with one line under each, of one
// category when chosen; a contact opens on the right as its side card (ThingCard.qml on the one
// frame, card-unity step 13e), in the page's place with no page margin: its fields changed where
// they show, each with « Annuler »; under them its own block (ContactBlock.qml: its picture,
// an office's hours, its agendas, the person of your household it is, how they reach you, its
// client, its place); « Écrire » and « Appeler » in its bar; its links' bar at the bottom.
// Deleting (Delete on its links' bar, or the row's menu) waits ten seconds with "Undo". A new
// contact's card opens where you are (« Nouveau ▸ Contact », the window's card host), its book
// the one Sioul chooses first, changed on its pill. "Duplicates" opens in the
// place of a card. Right click on a name for what is not in view. At the
// head, the household (« Proches », docs/persons.md): a person's page opens
// in the place of a card too, as their side card (PersonPage.qml); a new person's card where you are.
// Above the list, the views' one head (ViewHead.qml): the tabs Liste and
// Carte, ⋮ (Chercher les doublons, Importer…, Sélectionner) and ⚙; then
// Chercher, Carnets, Groupe, « Plus de critères… » (has or lacks a number,
// an e-mail address, a postal address, a title) and the order (by name, by
// last change), all kept on this device (`contactfilter`); folded to Chercher
// and « Filtres » on a phone or beside a card. The selection bar acts on many
// at once (ContactSelection.qml; one row on a phone); "Import…" reads a vCard or
// a CSV file (ContactImport.qml, in the window). A card of an address book
// you only read says so wherever it would be written (wave D). An office's
// card shows its opening hours beside its numbers (OpeningHours.qml), any
// other under More: changed by hand (OpeningHoursForm.qml), looked up when
// asked on an office's card alone (OpeningHoursLookup.qml), "Call back…" a
// task that follows them.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
import com.aurelienpierre.sioul

Item {
    id: page

    required property var sioul
    required property var theme
    required property var window

    // Read while shown: a page out of sight keeps what it showed, and reads
    // again when it comes back; results landing meanwhile cost nothing.
    property string contactsText: ""
    readonly property var shown: page.contactsText ? JSON.parse(page.contactsText) : ({ contacts: [], sentence: "", can_add: false, categories: [], category: "", filter: {}, books: [], counted: "", shown: 0, total: 0 })

    // A row menu's copy: on the clipboard, said in the status line ("Copied.").
    function copyFromRow(words) {
        if (page.sioul.copyText(words))
            page.sioul.status = page.sioul.text("ui-copied")
    }

    function takeShown() {
        if (page.visible) {
            page.contactsText = page.sioul.contacts
            // The search as this device kept it, once, while it is not being typed.
            if (!page.searchTaken && page.shown.filter && listHead.searchText === "" && !listHead.searchField.activeFocus) {
                listHead.searchText = page.shown.filter.name || ""
                page.searchTaken = true
            }
        }
    }
    property bool searchTaken: false

    // The filters as the core keeps them on this device (`contactfilter`): {books, group,
    // ungrouped, phone, email, address, title, name, sort, reverse}; each change goes back whole.
    readonly property var contactFilter: page.shown.filter || ({})
    readonly property var contactBooks: page.shown.books || []
    readonly property var wants: ["any", "has", "lacks"]
    // Has or lacks, set away from "any": « Plus de critères (n) ».
    readonly property int wantsSet: ["phone", "email", "address", "title"].filter(k => (page.contactFilter[k] || "any") !== "any").length
    // The filters set: the books, the group, then « Plus de critères ».
    readonly property int filtersSet: ((page.contactFilter.books || []).length > 0 ? 1 : 0) + ((page.contactFilter.groups || []).length > 0 || page.contactFilter.ungrouped === true ? 1 : 0) + page.wantsSet

    // The filter with one change, the words searched kept.
    function editFilter(change) {
        const next = Object.assign({ books: [], groups: [], ungrouped: false, phone: "any", email: "any", address: "any", title: "any", name: "", sort: "name", reverse: false }, page.contactFilter)
        change(next)
        next.name = listHead.searchText
        page.sioul.setContactsFilter(JSON.stringify(next))
    }

    // "Select": each row a box; the keys ticked, by file.
    property bool selecting: false
    property var selected: ({})
    readonly property var selectedKeys: Object.keys(page.selected)

    function select(key, on) {
        const next = Object.assign({}, page.selected)
        if (on)
            next[key] = true
        else
            delete next[key]
        page.selected = next
    }

    // Shift+Up or Shift+Down on a row: every card from the one the picking began at to the next.
    property string pickFrom: ""
    function pickNext(key, by) {
        const cards = listPlace.rows
        const at = cards.findIndex(c => c.key === key)
        const to = at + by
        if (at < 0 || to < 0 || to >= cards.length)
            return
        let from = cards.findIndex(c => c.key === page.pickFrom)
        if (from < 0 || page.selected[key] !== true)
            from = at
        page.pickFrom = cards[from].key
        const now = {}
        for (let i = Math.min(from, to); i <= Math.max(from, to); i++)
            now[cards[i].key] = true
        page.selecting = true
        page.selected = now
        list.currentIndex = to
        const row = list.itemAtIndex(to)
        if (row)
            row.forceActiveFocus(Qt.TabFocusReason)
    }

    // Contacts ⚙ opened (or closed), scrolled to a setting when one is named (the pictures' steps).
    function openSettings(open, key) {
        contactsSettings.show(open)
        if (open && key)
            Qt.callLater(() => contactsSettings.scrollTo(key))
    }

    // One of Contacts ⚙'s parts, by its objectName (the pictures' steps), or null.
    function settingsPart(name) {
        return contactsSettings.part(name, true)
    }

    // Every contact the filters show, ticked.
    function selectShown() {
        const next = {}
        for (const c of page.shown.contacts)
            next[c.key] = true
        page.selected = next
    }

    // The selection follows what is shown: another filter or search leaves
    // ticked only the cards still in sight, so "With them…" acts on what the
    // count says and the rows show (review F9).
    onShownChanged: {
        const ticked = Object.keys(page.selected)
        if (ticked.length === 0)
            return
        const inSight = {}
        for (const c of page.shown.contacts)
            inSight[c.key] = true
        const kept = ticked.filter(key => inSight[key] === true)
        if (kept.length === ticked.length)
            return
        const next = {}
        for (const key of kept)
            next[key] = true
        page.selected = next
    }

    // The address books a selection can move to: those that can be written.
    readonly property var writableBooks: (page.shown.books || []).filter(b => !b.read_only)

    Connections {
        target: page.sioul

        function onContactsChanged() {
            page.takeShown()
        }
    }
    onVisibleChanged: {
        page.takeShown()
        // The household as it is now: persons come from your other devices too.
        if (page.visible)
            household.reload()
    }
    Component.onCompleted: page.takeShown()
    // The contact open, by its file ("" none): its side card in the page's place (card-unity
    // step 13e), read and written off the window's thread by the card itself.
    property string openKey: ""
    readonly property bool cardOpen: page.openKey !== ""
    // The duplicates, in the place of a card: made the first time they are looked at.
    property bool duplicatesShown: false
    property bool duplicatesMade: false
    // A person of the household whose page is open, by id; "" none.
    property string personId: ""
    property bool personMade: false
    // On a phone, the contact open (or the duplicates, or a person's page) takes the page; Back
    // closes what is open (main.qml).
    readonly property bool canGoBack: page.cardOpen || page.duplicatesShown || page.personId !== ""
    function back() {
        if (page.personId !== "")
            page.openPerson("")
        else if (page.duplicatesShown)
            page.duplicatesShown = false
        else
            page.open("")
    }

    // Let go after a while unseen (PageKeeper.qml): made again with what it showed, held in the
    // keeper's memory (never written): the contact or the person's page open, the duplicates or
    // the map, its search words, the selection and the place in the list (its filter is Rust's);
    // never while « What Sioul keeps about… » waits for its files (its PDF is written here on
    // the answer) nor while « Ends… » waits for what it saved (said, the person read again).
    function keepMade() {
        const ending = endForm.item
        return page.keepsAsked !== "" || (ending !== null && Object.keys(ending.pending || {}).length > 0)
    }
    // Going (after `keptState`): the map taken down first by its own Loader, as when « Liste » is
    // chosen, so that the map and its tiles' requests end as they always do, not in the middle of
    // the page's own end; it shows again when the page is made again (`restoreState`).
    function leaving() {
        page.mapShown = false
    }
    function keptState() {
        return { person: page.personId, open: page.openKey, duplicates: page.duplicatesShown, map: page.mapShown, query: listHead.searchText, selecting: page.selecting, selected: page.selectedKeys, list: listScroll.place() }
    }
    function restoreState(state) {
        if (!state)
            return
        if ((state.query || "") !== listHead.searchText) {
            listHead.searchText = state.query || ""
            page.sioul.searchContacts(listHead.searchText)
        }
        if (page.mapShown !== (state.map === true))
            page.mapShown = state.map === true
        if (state.person)
            page.openPerson(state.person)
        else if (state.open)
            page.open(state.open)
        else if (state.duplicates)
            page.showDuplicates()
        if (state.selecting || page.selecting || (state.selected || []).length > 0 || page.selectedKeys.length > 0) {
            const chosen = {}
            for (const key of state.selected || [])
                chosen[key] = true
            page.selected = chosen
            page.selecting = state.selecting === true
        }
        listScroll.restore(state.list)
    }
    KeptScroll {
        id: listScroll

        sioul: page.sioul
        writes: false
        view: list
    }

    // A person's page, in the place of a card ("" closes it).
    function openPerson(id) {
        if (id !== "") {
            page.open("")
            page.duplicatesShown = false
            page.personMade = true
        }
        page.personId = id
        if (id !== "" && personLoader.item)
            (personLoader.item as PersonPage).reload()
    }

    // A new person on their side card where you are (card-unity step 13d): a name and a contact
    // card perhaps, tied to `tie` once made (Add…).
    function startPerson(name, card, tie) {
        const fill = { name: name || "" }
        if (card)
            fill.cards = card
        if (tie)
            fill.tie = tie
        page.window.cardHost.startNew("person", fill)
    }

    // The card made the first time one is opened: a list of names alone on a phone, most of the time.
    property bool cardMade: false

    // A contact's card in the page's place, by its file ("" closes it).
    function open(key) {
        if (key) {
            page.duplicatesShown = false
            page.personId = ""
            page.cardMade = true
        }
        page.openKey = key || ""
        if (key && cardLoader.item)
            cardLoader.item.show(key)
    }

    // The side card open, or null.
    function card() {
        return page.cardOpen && cardLoader.item ? cardLoader.item.card : null
    }
    // Its own block (ContactBlock.qml), or null.
    function block() {
        const card = page.card()
        return card ? card.contactPart : null
    }

    // For the window's tests: the open contact gets another number, written as its card writes one.
    function addNumber(number) {
        const card = page.card()
        if (!card || !card.there)
            return
        const phones = (card.thing.record.phones || []).concat([{ label: "home", value: number }])
        card.change(card.spots.find(s => s.field === "phones"), phones)
    }

    // The card's end in sight (`revealed`), for the window's images: on a phone it is below the screen.
    property int revealed: 0
    function revealDetails() {
        page.revealed += 1
    }
    onRevealedChanged: Qt.callLater(() => {
        const card = page.card()
        const flick = card ? card.scrollItem.contentItem as Flickable : null
        if (flick)
            flick.contentY = Math.max(0, flick.contentHeight - flick.height)
    })
    // The card back at its top (`raised`), for the window's images: after a change made far down it.
    property int raised: 0
    onRaisedChanged: {
        const card = page.card()
        const flick = card ? card.scrollItem.contentItem as Flickable : null
        if (flick)
            flick.contentY = 0
    }

    // For the window's images: the open card's hours changed by hand, looked up, asked, closed.
    function changeHours() {
        if (page.block())
            page.block().changeHours()
    }
    function lookUpHours() {
        if (page.block())
            page.block().lookUpHours()
    }
    function lookUpAsk() {
        if (page.block())
            page.block().lookUpAsk()
    }
    function closeHours() {
        if (page.block())
            page.block().closeHours()
    }

    // The first contact, for the window's images.
    function openFirst() {
        if (page.shown.contacts.length > 0)
            page.open(page.shown.contacts[0].key)
    }

    // The duplicates in the place of a card, the card closed.
    function showDuplicates() {
        page.open("")
        page.duplicatesMade = true
        page.duplicatesShown = true
    }

    // The duplicates' view, made now if it was not (the window's tests).
    function duplicatesNow() {
        page.duplicatesMade = true
        return duplicatesLoader.item
    }

    // A new contact's card where you are (the window's card host, card-unity step 13e); `number`
    // filled in when given (a call's line on the Porch, on a computer); `tie` the address of what
    // Add… made it from, tied to it once made.
    function startNew(number, tie) {
        const fill = {}
        if (number)
            fill.phones = [{ label: "", value: number }]
        if (tie)
            fill.tie = tie
        page.window.cardHost.startNew("contact", fill)
    }

    // The map instead of the list: every contact placed, a pin opening its card.
    property bool mapShown: false
    property var places: ({ allowed: false, tiles: "", pins: [], waiting: 0, locating: false, stopped: "" })

    function reloadPlaces() {
        page.places = JSON.parse(page.sioul.mapView() || "{}")
    }

    onMapShownChanged: if (page.mapShown) page.reloadPlaces()

    Connections {
        target: page.sioul

        function onPlacesChanged() {
            page.reloadPlaces()
        }
    }

    // The open contact written by another program (an agent, a sync) is read again by its card
    // itself (ThingCard.qml, `onItemsChanged`), wherever it is open (review 68 R68-1).
    Connections {
        target: page.sioul
        ignoreUnknownSignals: true

        // Its card written here: a move into another book follows its new file; a card made
        // here comes into view in the list once it holds it; Delete on its card closes it.
        function onThingWritten(token, answer) {
            const read = JSON.parse(answer || "{}")
            if (read.kind !== "contact" || read.id !== page.openKey)
                return
            if ((read.now || "") !== "" && read.now !== read.id)
                page.openKey = read.now
            if (read.removed === true)
                page.open("")
        }
        function onThingMade(token, answer) {
            const read = JSON.parse(answer || "{}")
            if (read.kind === "contact" && (read.id || "") !== "")
                listPlace.reveal(read.id)
        }
    }

    Shortcut {
        sequence: "Escape"
        // A card open over the page takes Escape first (main.qml).
        enabled: page.visible && !page.window.cardRef && (page.cardOpen || page.duplicatesShown)
        onActivated: {
            page.duplicatesShown = false
            page.open("")
        }
    }

    RowLayout {
        id: columns

        // A card in the page's place keeps no page margin on its top, right and bottom (its
        // ground and its line on the left are the card's, card-unity §3.1); on a phone, where it
        // takes the page alone, none on its left either.
        readonly property bool carded: page.cardOpen || page.personId !== ""

        anchors.fill: parent
        anchors.margins: page.theme.gap
        anchors.topMargin: columns.carded ? 0 : page.theme.gap
        anchors.rightMargin: columns.carded ? 0 : page.theme.gap
        anchors.bottomMargin: columns.carded ? 0 : page.theme.gap
        anchors.leftMargin: columns.carded && page.window.compact ? 0 : page.theme.gap
        spacing: page.theme.gap

        ColumnLayout {
            id: listColumn

            // Alone, the list takes the page; beside a card or the duplicates, its left part.
            readonly property bool alone: !page.cardOpen && !page.duplicatesShown && page.personId === ""
            // The width its row gives it: what its head measures its room on.
            readonly property real given: listColumn.alone ? columns.width : Math.round((columns.width - columns.spacing) * 0.38)

            visible: !(page.window.compact && (page.cardOpen || page.duplicatesShown || page.personId !== ""))
            Layout.fillHeight: true
            Layout.fillWidth: alone
            Layout.minimumWidth: 0
            Layout.preferredWidth: listColumn.given
            spacing: 8

            // The one head (ViewHead.qml): the tabs Liste and Carte with ⋮ (Chercher les
            // doublons, Importer…, Sélectionner) and ⚙ at their right; then Chercher, Carnets,
            // Groupe, « Plus de critères… » (has or lacks a number, an e-mail address, a postal
            // address, a title) and the order. No « new » button: « Nouveau » makes a contact.
            // Narrow beside a card, or on a phone, the tools fold to Chercher and « Filtres ».
            ViewHead {
                id: listHead

                objectName: "contactsHead"
                Layout.fillWidth: true
                sioul: page.sioul
                theme: page.theme
                manual: "contacts#in-short"
                manualAbout: page.sioul.text("ui-contacts")
                filtersSet: page.filtersSet
                selectable: !page.mapShown && page.shown.contacts.length > 0
                onSearched: searching.restart()
                onNewAsked: page.window.showNewMenu(listHead.toolsLine)
                onSelectAsked: page.selecting = true
                // Every filter back to rest, the group boxes ticked again as Papers' are (review 8 N1).
                onShowAll: {
                    groupDrop.cleared = false
                    page.editFilter(f => {
                        f.books = []
                        f.groups = []
                        f.ungrouped = false
                        f.phone = "any"
                        f.email = "any"
                        f.address = "any"
                        f.title = "any"
                    })
                }
                moreActions: [
                    Action {
                        objectName: "contactsDuplicates"
                        text: page.sioul.text("contacts-find-duplicates")
                        checkable: true
                        checked: page.duplicatesShown
                        onTriggered: {
                            if (page.duplicatesShown)
                                page.duplicatesShown = false
                            else
                                page.showDuplicates()
                        }
                    },
                    // A vCard or a CSV file read, its contacts imported (ContactImport.qml).
                    Action {
                        objectName: "contactsImport"
                        text: page.sioul.text("books-import")
                        onTriggered: importFile.open()
                    }
                ]
                tabs: Tabs {
                    objectName: "contactsTabs"
                    theme: page.theme
                    name: page.sioul.text("ui-contacts")
                    model: [{ id: "list", text: page.sioul.text("map-list") }, { id: "map", text: page.sioul.text("map-show") }]
                    current: page.mapShown ? "map" : "list"
                    onChosen: id => page.mapShown = id === "map"
                }
                settings: SettingsButton {
                    id: contactsSettings

                    objectName: "contactsSettings"
                    sioul: page.sioul
                    theme: page.theme
                    view: "contacts"
                }
                sort: SortDrop {
                    objectName: "contactsSort"
                    visible: !page.mapShown
                    sioul: page.sioul
                    theme: page.theme
                    options: [{ id: "name", text: page.sioul.text("view-sort-name") }, { id: "changed", text: page.sioul.text("view-sort-changed") }]
                    chosen: page.contactFilter.sort || "name"
                    reverse: page.contactFilter.reverse === true
                    onPicked: id => page.editFilter(f => f.sort = id)
                    onReversed: on => page.editFilter(f => f.reverse = on)
                }

                // The address books shown: every one, or those ticked.
                FilterDrop {
                    objectName: "contactFiltersBooks"
                    visible: page.contactBooks.length > 1
                    sioul: page.sioul
                    theme: page.theme
                    kind: "books"
                    name: page.sioul.text("view-filter-books")
                    options: page.contactBooks.map(b => ({ id: b.place, text: b.name }))
                    usual: page.contactBooks.map(b => b.place)
                    chosen: (page.contactFilter.books || []).length > 0 ? page.contactFilter.books : page.contactBooks.map(b => b.place)
                    onPicked: ids => page.editFilter(f => f.books = ids.length === page.contactBooks.length ? [] : ids)
                }
                // Groups, or in none: what decides who reaches you, never the book. Categories
                // never exclude each other (the owner's rule of 22 December 2026): boxes, a card
                // in any one ticked shows; none or every one ticked, no filter.
                FilterDrop {
                    id: groupDrop

                    readonly property var ids: (page.shown.categories || []).concat(["\u0001none"])
                    // « Tout » unticked: every box empty, to tick from, every card still shown;
                    // never ticked again under the hand (review 6, R6-7).
                    property bool cleared: false

                    objectName: "contactFiltersGroup"
                    sioul: page.sioul
                    theme: page.theme
                    kind: "group"
                    name: page.sioul.text("view-filter-group")
                    options: (page.shown.categories || []).map(g => ({ id: g, text: g })).concat([{ id: "\u0001none", text: page.sioul.text("contacts-filter-group-none") }])
                    usual: groupDrop.cleared ? [] : groupDrop.ids
                    chosen: (page.contactFilter.groups || []).length === 0 && page.contactFilter.ungrouped !== true ? (groupDrop.cleared ? [] : groupDrop.ids) : (page.contactFilter.groups || []).concat(page.contactFilter.ungrouped === true ? ["\u0001none"] : [])
                    onPicked: ids => page.editFilter(f => {
                        groupDrop.cleared = ids.length === 0
                        const every = ids.length === 0 || ids.length === groupDrop.ids.length
                        f.ungrouped = !every && ids.indexOf("\u0001none") >= 0
                        f.groups = every ? [] : ids.filter(id => id !== "\u0001none")
                    })
                }
                // Has, or lacks: a phone number, an e-mail address, a postal address, a title;
                // and how many show.
                MoreCriteria {
                    objectName: "contactFiltersMore"
                    sioul: page.sioul
                    theme: page.theme
                    setCount: page.wantsSet

                    Repeater {
                        model: ["phone", "email", "address", "title"]

                        delegate: PlainComboBox {
                            id: want

                            required property string modelData

                            objectName: "contactFiltersWant"
                            Layout.fillWidth: true
                            Layout.preferredWidth: 260
                            model: page.wants.map(w => page.sioul.text("contacts-filter-" + want.modelData + "-" + w))
                            currentIndex: Math.max(0, page.wants.indexOf(page.contactFilter[want.modelData] || "any"))
                            font.weight: currentIndex > 0 ? Font.DemiBold : Font.Normal
                            Accessible.name: page.sioul.text("contacts-filter-" + want.modelData)
                            onActivated: index => page.editFilter(f => f[want.modelData] = page.wants[index])
                        }
                    }
                    Label {
                        objectName: "contactFiltersCount"
                        visible: text !== ""
                        text: page.shown.counted || ""
                        textFormat: Text.PlainText
                        color: page.theme.muted
                    }
                }
            }
            Timer {
                id: searching

                interval: 250
                onTriggered: page.sioul.searchContacts(listHead.searchText)
            }

            // The household, at the head: you, the others, a person to add.
            Household {
                id: household

                Layout.fillWidth: true
                sioul: page.sioul
                theme: page.theme
                chosen: page.personId
                onOpenPerson: id => page.openPerson(id)
                onAddPerson: page.startPerson("", "", "")
                onNotAPerson: id => {
                    if (page.personId === id)
                        page.openPerson("")
                }
                // Renamed on their card, its title.
                onRenamePerson: id => page.openPerson(id)
            }

            // The selection: how many, all shown, what to do with them; one row on a phone.
            ContactSelection {
                visible: page.selecting && !page.mapShown
                Layout.fillWidth: true
                sioul: page.sioul
                theme: page.theme
                compact: page.window.compact
                keys: page.selectedKeys
                shownCount: page.shown.contacts.length
                books: page.writableBooks
                groups: page.shown.categories || []
                onSelectShown: page.selectShown()
                onSelectNone: page.selected = {}
                onEnded: page.selected = {}
                onFinished: {
                    page.selecting = false
                    page.selected = {}
                }
            }

            Label {
                visible: page.shown.sentence !== ""
                Layout.fillWidth: true
                text: page.shown.sentence
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: page.theme.muted
            }

            // The map: asked first whether addresses may be placed.
            ColumnLayout {
                visible: page.mapShown
                Layout.fillWidth: true
                Layout.fillHeight: true
                spacing: 8

                Label {
                    visible: !page.places.allowed
                    Layout.fillWidth: true
                    text: page.sioul.text("map-allow")
                    wrapMode: Text.Wrap
                    color: page.theme.text
                }
                RowLayout {
                    visible: !page.places.allowed || page.places.waiting > 0 || page.places.locating
                    Layout.fillWidth: true

                    Label {
                        visible: page.places.allowed
                        Layout.fillWidth: true
                        // The map's search service set to None or refused today: said, nothing to press (map.rs).
                        text: page.places.locating ? page.sioul.text("map-locating") : (page.places.stopped || "") !== "" ? page.places.stopped : page.sioul.textArgs("map-waiting", JSON.stringify({ n: page.places.waiting }))
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: page.theme.muted
                    }
                    Button {
                        visible: !page.places.locating && (page.places.stopped || "") === ""
                        text: page.places.allowed ? page.sioul.text("map-place") : page.sioul.text("map-allow-button")
                        icon.name: "mark-location"
                        icon.color: page.theme.text
                        onClicked: page.sioul.locateAddresses(true)
                    }
                }
                Label {
                    visible: page.places.allowed && page.places.pins.length === 0 && !page.places.locating && page.places.waiting === 0
                    Layout.fillWidth: true
                    text: page.sioul.text("map-none")
                    wrapMode: Text.Wrap
                    color: page.theme.muted
                }
                Loader {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    // Once this device's relay runs: the map's plugin reads its address once.
                    active: page.mapShown && page.places.pins.length > 0 && page.places.tiles !== ""

                    sourceComponent: ContactMap {
                        theme: page.theme
                        tiles: page.places.tiles
                        pins: page.places.pins
                        chosen: page.openKey
                        onPinClicked: key => page.open(key)
                    }
                }
            }

            // A card added, changed or deleted: the list keeps its place (ListPlace.qml).
            ListPlace {
                id: listPlace

                view: list
                source: page.shown.contacts
                scope: [page.shown.filter, page.shown.category]
            }
            ListView {
                id: list

                visible: !page.mapShown
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                spacing: 2
                model: listPlace.rows
                ScrollBar.vertical: ScrollBar {}
                // Rows given again to the contacts scrolled in, rather than made anew: a
                // phone made and shaped each one at every pass.
                reuseItems: true
                cacheBuffer: 600

                delegate: ItemDelegate {
                    id: row

                    required property var modelData

                    width: list.width - 12
                    padding: 10
                    highlighted: page.openKey === row.modelData.key || (page.selecting && page.selected[row.modelData.key] === true)
                    // Its words for a screen reader, which heard nothing of the row (accessibility pass 1):
                    // its title and name, then its line (an address, a number).
                    Accessible.name: [[row.modelData.title || "", row.modelData.name || ""].filter(t => t !== "").join(" "), row.modelData.detail || ""].filter(t => t !== "").join(", ")
                    Accessible.selectable: page.selecting
                    Accessible.selected: page.selecting && page.selected[row.modelData.key] === true
                    onClicked: {
                        if (page.selecting)
                            page.select(row.modelData.key, page.selected[row.modelData.key] !== true)
                        else
                            page.open(row.modelData.key)
                    }
                    // Space opens it (the button's own press), Ctrl+Space selects it.
                    Keys.onSpacePressed: event => {
                        event.accepted = (event.modifiers & Qt.ControlModifier) !== 0
                        if (!event.accepted || event.isAutoRepeat)
                            return
                        page.selecting = true
                        page.select(row.modelData.key, page.selected[row.modelData.key] !== true)
                    }
                    Keys.onReturnPressed: page.open(row.modelData.key)
                    Keys.onEnterPressed: page.open(row.modelData.key)

                    background: Rectangle {
                        color: row.highlighted || row.hovered ? page.theme.surface : "transparent"
                        radius: page.theme.radius
                        border.color: row.visualFocus ? page.theme.focus : row.highlighted ? page.theme.line : "transparent"
                    }

                    // The Menu key: its menu, by the row.
                    Keys.onPressed: event => {
                        if (page.theme.menuKey(event, row)) {
                            const menu = rowMenu.now()
                            menu.target = row.modelData
                            menu.popup()
                        } else if ((event.key === Qt.Key_Up || event.key === Qt.Key_Down) && (event.modifiers & ~Qt.KeypadModifier) === Qt.ShiftModifier && row.activeFocus) {
                            event.accepted = true
                            page.pickNext(row.modelData.key, event.key === Qt.Key_Up ? -1 : 1)
                        }
                    }
                    // On a touch screen, the menu comes at a long press; letting go then opens nothing.
                    onPressAndHold: {
                        row.Window.window.menuAt = row.mapToItem(null, row.pressX, row.pressY)
                        const menu = rowMenu.now()
                        menu.target = row.modelData
                        menu.popup()
                    }
                    TapHandler {
                        acceptedButtons: Qt.RightButton
                        // A touch has no buttons: on a touch screen, the row's long press.
                        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                        onTapped: {
                            const menu = rowMenu.now()
                            menu.target = row.modelData
                            menu.popup()
                        }
                    }

                    contentItem: RowLayout {
                        spacing: 10

                        // Selecting: its box.
                        CheckBox {
                            objectName: "contactRowBox"
                            visible: page.selecting
                            checked: page.selected[row.modelData.key] === true
                            Accessible.name: page.theme.plain(row.modelData.name)
                            onToggled: page.select(row.modelData.key, checked)
                        }
                        Avatar {
                            theme: page.theme
                            source: row.modelData.photo
                            name: row.modelData.name
                            size: 32
                        }
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 5

                                // Its title, greyed, before the name (its field, `N`'s prefix).
                                Label {
                                    objectName: "contactRowTitle"
                                    visible: (row.modelData.title || "") !== ""
                                    text: row.modelData.title || ""
                                    textFormat: Text.PlainText
                                    color: page.theme.muted
                                }
                                Label {
                                    Layout.fillWidth: true
                                    text: row.modelData.name
                                    textFormat: Text.PlainText
                                    elide: Text.ElideRight
                                    color: page.theme.text
                                }
                            }
                            Label {
                                visible: row.modelData.detail !== ""
                                Layout.fillWidth: true
                                text: row.modelData.detail
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                color: page.theme.muted
                                font.pixelSize: 13
                            }
                        }
                    }
                }
            }
        }

        // The contact's side card, in the page's place (card-unity step 13e): the window's one
        // card for every type (ThingCard.qml), its own block under its fields (ContactBlock.qml),
        // made with the first one opened. What it asks of its host: its ✕ closes the page's place.
        Loader {
            id: cardLoader

            active: page.cardMade
            visible: page.cardOpen
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumWidth: 0
            Layout.preferredWidth: Math.round((columns.width - columns.spacing) * 0.62)

            sourceComponent: Component {
                Item {
                    id: pane

                    readonly property ThingCard card: thing

                    // The card shown, by its file.
                    function show(key) {
                        host.opened += 1
                        host.ref = { card: "thing", kind: "contact", itemId: key, making: false }
                        thing.openedAt = host.opened
                        thing.show("contact", key, false)
                    }

                    QtObject {
                        id: host

                        readonly property bool inPage: true
                        readonly property var window: page.window
                        readonly property var previous: null
                        property int opened: 0
                        property var ref: null

                        function named(itemId, title) {
                        }
                        function close() {
                            page.open("")
                        }
                        function back() {
                            page.open("")
                        }
                    }

                    ThingCard {
                        id: thing

                        objectName: "contactCard"
                        anchors.fill: parent
                        sioul: page.sioul
                        theme: page.theme
                        window: page.window
                        host: host
                    }

                    Component.onCompleted: {
                        if (page.openKey !== "")
                            pane.show(page.openKey)
                    }
                }
            }
        }

        // The duplicates, in the place of a card: made the first time they are looked at.
        Loader {
            id: duplicatesLoader

            active: page.duplicatesMade
            visible: page.duplicatesShown
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumWidth: 0
            Layout.preferredWidth: Math.round((columns.width - columns.spacing) * 0.62)

            sourceComponent: Component {
                ContactDuplicates {
                    sioul: page.sioul
                    theme: page.theme
                    compact: duplicatesLoader.width < 560
                    onOpenContact: key => page.open(key)
                    onCloseAsked: page.duplicatesShown = false
                }
            }
        }

        // A person's page, in the place of a card: made the first time one is opened.
        Loader {
            id: personLoader

            active: page.personMade
            visible: page.personId !== ""
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumWidth: 0
            Layout.preferredWidth: Math.round((columns.width - columns.spacing) * 0.62)

            sourceComponent: Component {
                PersonPage {
                    theme: page.theme
                    sioul: page.sioul
                    window: page.window
                    personId: page.personId
                    onCloseAsked: page.openPerson("")
                    onOpenContact: key => page.open(key)
                    onKeepsAsked: person => {
                        keepsFolder.person = person
                        keepsFolder.open()
                    }
                    onEndAsked: person => endForm.now().ask(person)
                }
            }
        }
    }

    // Right click on a name.
    Later {
        id: rowMenu

        sourceComponent: Component {
            SioulMenu {
                id: rowMenuForm

                property var target: null
                readonly property var source: rowMenuForm.target ? { uri: rowMenuForm.target.uri, kind: "contact", key: rowMenuForm.target.key, title: rowMenuForm.target.name, name: rowMenuForm.target.name, address: rowMenuForm.target.email } : null

                // A card of a book you only read: said, and neither Edit nor Delete offered.
                MenuItem {
                    objectName: "contactRowReadOnly"
                    visible: rowMenuForm.target !== null && rowMenuForm.target.read_only === true
                    height: visible ? implicitHeight : 0
                    enabled: false
                    text: page.sioul.text("contact-read-only")
                }
                MenuItem {
                    objectName: "contactRowEdit"
                    enabled: rowMenuForm.target !== null && rowMenuForm.target.read_only !== true
                    text: page.sioul.text("ui-edit")
                    // Its card, each field changed where it shows (card-unity step 13e).
                    onTriggered: page.open(rowMenuForm.target.key)
                }
                MenuItem {
                    objectName: "contactRowDelete"
                    enabled: rowMenuForm.target !== null && rowMenuForm.target.read_only !== true
                    text: page.sioul.text("ui-delete")
                    onTriggered: {
                        if (page.openKey === rowMenuForm.target.key)
                            page.open("")
                        page.sioul.deleteContact(rowMenuForm.target.key)
                    }
                }
                // What the row shows, copied without opening the card (CopyText.qml copies it on the card).
                MenuItem {
                    objectName: "contactRowCopyName"
                    visible: rowMenuForm.target !== null && (rowMenuForm.target.name || "") !== ""
                    height: visible ? implicitHeight : 0
                    text: page.sioul.text("person-copy-name")
                    onTriggered: page.copyFromRow(rowMenuForm.target.name)
                }
                MenuItem {
                    objectName: "contactRowCopyEmail"
                    visible: rowMenuForm.target !== null && (rowMenuForm.target.email || "") !== ""
                    height: visible ? implicitHeight : 0
                    text: page.sioul.text("copy-email")
                    onTriggered: page.copyFromRow(rowMenuForm.target.email)
                }
                MenuItem {
                    objectName: "contactRowCopyPhone"
                    visible: rowMenuForm.target !== null && (rowMenuForm.target.phone || "") !== ""
                    height: visible ? implicitHeight : 0
                    text: page.sioul.text("copy-phone")
                    onTriggered: page.copyFromRow(rowMenuForm.target.phone)
                }
                MenuSeparator {}
                AddMenu {
                    sioul: page.sioul
                    window: page.window
                    source: rowMenuForm.source
                }
                MenuItem {
                    text: page.sioul.text("ui-link-existing")
                    onTriggered: page.window.linkFrom(rowMenuForm.source)
                }
            }
        }
    }

    // "What Sioul keeps about…": where to save it; its papers' files copied there, its page written as a PDF.
    PdfWriter {
        id: pdf
    }
    FolderDialog {
        id: keepsFolder

        property var person: null

        objectName: "personKeepsFolder"

        onAccepted: {
            // On Windows the address is file:///C:/…, on Android a folder of the phone's storage (Theme.localPath).
            const folder = page.theme.localPath(keepsFolder.selectedFolder)
            if (folder === "") {
                page.sioul.status = page.sioul.text("folder-not-on-device")
                return
            }
            page.keepsAsks += 1
            page.keepsAsked = "person-keeps " + keepsFolder.person.id + " " + page.keepsAsks
            page.sioul.personAct(page.keepsAsked, "keeps", JSON.stringify({ id: keepsFolder.person.id, folder: folder }))
        }
    }
    // Its files copied and its page made by the forms' thread (`personAct("keeps")`, review 63
    // R63-10); its PDF written here on its own answer, what happened said in the status line.
    property string keepsAsked: ""
    property int keepsAsks: 0
    function keepsHeard(token, text) {
        if (token === "" || token !== page.keepsAsked)
            return
        page.keepsAsked = ""
        const made = JSON.parse(text || "{}")
        if (made.problem) {
            page.sioul.status = made.problem
            return
        }
        const failed = pdf.write(made.html, made.pdf)
        page.sioul.status = failed !== "" ? page.sioul.textWith("invoice-not-written", "path", failed) : page.sioul.textWith("person-keeps-saved", "path", made.folder)
    }
    Connections {
        target: page.sioul
        ignoreUnknownSignals: true

        function onThingWritten(token, answer) {
            page.keepsHeard(token, answer)
        }
    }

    // "Ends…": the day it ended; for a partner, their own papers saved to hand back, then taken out if you say so.
    Later {
        id: endForm

        objectName: "personEndForm"
        sourceComponent: Component {
            SafeDialog {
                id: ending

                property var person: null
                property string folder: ""
                property string problem: ""

                // Written by the forms' thread (`personAct("end")`, review 63 R63-10). Each asked
                // and not yet answered, by its token: {id, folder}, kept whatever the dialog does
                // meanwhile (« Cancel », opened again for someone else), so that every answer is
                // heard and said (review 69 R69-4); « Ends » waits while the person shown has one;
                // another asker's answer is not this dialog's.
                property var pending: ({})
                readonly property bool asking: ending.person !== null && Object.keys(ending.pending).some(token => ending.pending[token].id === ending.person.id)
                function save() {
                    if (ending.asking)
                        return
                    ending.problem = ""
                    const token = "person-end " + ending.person.id + " " + Date.now()
                    const pending = Object.assign({}, ending.pending)
                    pending[token] = { id: ending.person.id, folder: ending.folder }
                    ending.pending = pending
                    page.sioul.personAct(token, "end", JSON.stringify({ id: ending.person.id, ending: JSON.stringify({ until: endDay.date, folder: ending.folder, take_out: takeOut.checked }) }))
                }
                // Its answer: said in the dialog while it is open on that person, else in the
                // status line; once written, the household and the person's page read again.
                function heard(token, text) {
                    if (token === "" || !Object.prototype.hasOwnProperty.call(ending.pending, token))
                        return
                    const asked = ending.pending[token]
                    const pending = Object.assign({}, ending.pending)
                    delete pending[token]
                    ending.pending = pending
                    const answer = JSON.parse(text || "{}")
                    const here = ending.opened && ending.person !== null && ending.person.id === asked.id
                    if (answer.problem) {
                        if (here)
                            ending.problem = answer.problem
                        else
                            page.sioul.status = answer.problem
                        return
                    }
                    if (answer.saved > 0)
                        page.sioul.status = page.sioul.textArgs("person-ends-saved", JSON.stringify({ n: answer.saved, path: asked.folder }))
                    if (here)
                        ending.close()
                    household.reload()
                    if (personLoader.item)
                        (personLoader.item as PersonPage).reload()
                }
                readonly property Connections acted: Connections {
                    target: page.sioul
                    ignoreUnknownSignals: true

                    function onThingWritten(token, answer) {
                        ending.heard(token, answer)
                    }
                }

                function ask(person) {
                    ending.person = person
                    ending.folder = ""
                    ending.problem = ""
                    endDay.date = ""
                    takeOut.checked = false
                    ending.open()
                }

                parent: Overlay.overlay
                anchors.centerIn: parent
                modal: true
                width: Math.min(460, ending.roomWidth - 2 * page.theme.gap)
                title: ending.person ? page.theme.plain(page.sioul.textWith("person-ends-title", "name", ending.person.name)) : ""

                header: DialogHead {
                    sioul: page.sioul
                    theme: page.theme
                    title: ending.title
                    closes: false
                }

                contentItem: ScrollView {
                    id: endingScroll

                    contentWidth: availableWidth
                    clip: true

                    ColumnLayout {
                        width: endingScroll.availableWidth
                        spacing: 8

                        Label {
                            text: page.sioul.text("person-ends-on")
                            color: page.theme.muted
                        }
                        DateField {
                            id: endDay

                            objectName: "personEndDay"
                            theme: page.theme
                            sioul: page.sioul
                            locale: page.window.sioulLocale
                            pickLabel: page.sioul.text("event-pick-day")
                        }
                        // A partner's own papers go back with them; those of two stay, the household's past.
                        Label {
                            visible: ending.person !== null && ending.person.partner === true
                            Layout.fillWidth: true
                            text: page.sioul.text("person-ends-hand-back")
                            wrapMode: Text.Wrap
                            color: page.theme.text
                        }
                        RowLayout {
                            visible: ending.person !== null && ending.person.partner === true
                            Layout.fillWidth: true
                            spacing: 6

                            Label {
                                Layout.fillWidth: true
                                text: ending.folder === "" ? "—" : ending.folder
                                textFormat: Text.PlainText
                                elide: Text.ElideMiddle
                                color: page.theme.text
                            }
                            Button {
                                text: page.sioul.text("papers-choose")
                                onClicked: handBack.open()
                            }
                        }
                        CheckBox {
                            id: takeOut

                            visible: ending.person !== null && ending.person.partner === true
                            enabled: ending.folder !== ""
                            Layout.fillWidth: true
                            text: page.sioul.text("person-ends-take-out")
                        }
                        Label {
                            visible: ending.problem !== ""
                            Layout.fillWidth: true
                            text: ending.problem
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: page.theme.warm
                        }
                    }
                }

                footer: DialogFoot {
                    sioul: page.sioul
                    theme: page.theme
                    mainName: "personEndSave"
                    cancelName: "personEndCancel"
                    mainEnabled: !ending.asking
                    // What it does cannot be undone: pressed, never by Ctrl+Enter.
                    finishes: false
                    mainText: page.sioul.text("person-ends")
                    onAccepted: ending.save()
                    onRejected: ending.close()
                }

                FolderDialog {
                    id: handBack

                    onAccepted: ending.folder = page.theme.localPath(handBack.selectedFolder)
                }
            }
        }
    }

    // "Import…": a vCard or a CSV file, read on this device (contactimport.rs).
    FileDialog {
        id: importFile

        nameFilters: [page.sioul.text("import-file-kinds") + " (*.vcf *.vcard *.csv)"]
        // Its address as chosen: Rust reads a file's (file:///C:/… on Windows too), and a
        // phone's content: address through a copy Android makes for it (chosen.rs).
        onAccepted: page.sioul.importContacts(importFile.selectedFile.toString())
    }
}

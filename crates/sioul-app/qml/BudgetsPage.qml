// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The budgets page (docs/accounting.md, "The budgets page"; the money
// ledger's design §6), in five tabs: Overview, the one it always opens on
// and the only one the hours filter (each account until its next income,
// the one chart, each budget in words, what is coming); Budgets, every
// budget under its area, the reserves, the bank accounts, the contracts;
// Movements, the full ledger; From mail, every mail about money kept here;
// Invoices, every invoice and draft (InvoicesTab.qml). On a phone the tabs'
// row scrolls sideways when it is wider than the screen.
// A notice or a link opens the tab and the row it names. Overview is made
// with the page; Budgets without holding the window, just after it on a
// computer, the first time it shows on a phone, where each object counts
// (tst_coming.qml), and there only what is in sight (MoneyBudgets.qml); the
// other two the first time they show. A budget opened shows its ledger and
// its balance in place of the tabs. Its ⚙, at the end of the tabs' row,
// holds the reminder before a planned payment (`settings::for_view("money")`).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Item {
    id: page

    required property var sioul
    required property var theme
    required property var window

    // Read while shown: a page out of sight keeps what it showed, and reads
    // again when it comes back; results landing meanwhile cost nothing.
    property string budgetsText: ""
    readonly property var view: page.budgetsText ? JSON.parse(page.budgetsText) : null
    // The tab shown: 0 Overview, 1 Budgets, 2 Movements, 3 From mail, 4 Invoices.
    property int tab: 0
    // The tabs not made with the page, each kept once made.
    property bool budgetsMade: false
    property bool movementsMade: false
    property bool mailMade: false
    property bool invoicesMade: false
    // The tab the declaration view was opened from (Invoices), which its Back gives again; -1 none.
    property int declarationFrom: -1
    // On a phone, Back closes what the page opened, back to its list (the
    // review of phase 3, F15): a budget's ledger, the declaration view, an
    // invoice's pane, a draft's editor (what was typed written first).
    readonly property bool canGoBack: page.openId !== ""
        || (page.tab === 4 && page.invoices !== null && ((page.invoices as InvoicesTab).draftId !== "" || (page.invoices as InvoicesTab).invoice !== null))
        || (page.tab === 2 && page.movements !== null && (page.movements as MovementsTab).declaration !== null)

    function back() {
        if (page.openId !== "")
            page.openId = ""
        else if (page.tab === 4 && page.invoices !== null)
            (page.invoices as InvoicesTab).back()
        else if (page.tab === 2 && page.movements !== null)
            (page.movements as MovementsTab).closeDeclaration()
    }

    // What was typed in an invoice's editor, written now (Quit, Sioul put away). Returns whether
    // it was: a save that failed leaves it waiting in the editor, its reason said.
    function flushInvoices() {
        if (page.invoices !== null)
            return (page.invoices as InvoicesTab).flush()
        return true
    }

    // Let go after a while unseen (PageKeeper.qml): never while an invoice's editor holds changes
    // not written (being typed, or a save that failed: its reason said in the status line) or a
    // new draft is asked; going, what the editor holds is written first, and a save that fails
    // then keeps the page (`leaving` false). Nothing more to give back: hidden, the page opens
    // on Overview next time (`onVisibleChanged`).
    function keepMade() {
        return page.invoices !== null && (page.invoices as InvoicesTab).unsaved()
    }
    function leaving() {
        return page.flushInvoices()
    }

    function takeShown() {
        if (page.visible)
            page.budgetsText = page.sioul.budgets
    }

    Connections {
        target: page.sioul

        function onBudgetsChanged() {
            page.takeShown()
        }
    }
    // The page always opens on Overview: facts reach you unasked there (finding 39).
    onVisibleChanged: {
        if (!page.visible)
            page.tab = 0
        page.takeShown()
    }
    onTabChanged: {
        if (page.tab === 1)
            page.budgetsMade = true
        if (page.tab === 2)
            page.movementsMade = true
        if (page.tab === 3)
            page.mailMade = true
        if (page.tab === 4)
            page.invoicesMade = true
    }
    Component.onCompleted: {
        if (!page.window.compact)
            page.budgetsMade = true
        page.takeShown()
    }
    // A budget opened: its ledger and its balance.
    property string openId: ""
    // The budget's detail, made the first time one opens.
    property bool detailMade: false
    onOpenIdChanged: {
        if (page.openId !== "")
            page.detailMade = true
    }

    // A money row's message, in Mail: by its address ("mid:…", the copy that
    // ranks first; "sioul:mail/…" for one without a Message-ID), or, for a
    // row an older Sioul recorded, by its file ("file:…").
    function openMessage(key) {
        if (key.startsWith("file:"))
            page.window.openThing({ kind: "mail", uri: "", key: key.slice("file:".length) })
        else
            page.window.openThing(JSON.parse(page.sioul.linkTarget("", key) || "null") || { uri: key, kind: "mail", key: "" })
    }

    // A tab shown, the budget open closed.
    function showTab(index) {
        page.openId = ""
        page.tab = index
    }

    // A movement added by hand: its side card where you are (card-unity step 11), its title
    // and its tie given.
    function startNew(fill) {
        page.window.openCard({ kind: "movement", making: true, fill: { title: fill ? fill.title || "" : "", tie: fill ? fill.tie || "" : "" } })
    }

    // A movement opened in the Movements tab, by its address (a link, a notice, a reminder).
    function openMovement(address) {
        page.showTab(2)
        Qt.callLater(() => {
            if (movementsTab.item)
                (movementsTab.item as MovementsTab).openMovement(address)
        })
    }

    // The Budgets tab made now, when asked before it was (the bank, the contracts).
    function budgetsNow() {
        budgetsTab.asynchronous = false
        page.budgetsMade = true
        return budgetsTab.item
    }

    function bankNow() {
        return page.budgetsNow().bankNow()
    }

    function contractsNow() {
        return page.budgetsNow().contractsNow()
    }

    // The Budgets tab, its bank accounts and its contracts once made (on a phone, each
    // when it comes in sight: MoneyBudgets.qml); null until then.
    readonly property var budgetsShown: budgetsTab.item
    readonly property var contracts: budgetsTab.item ? (budgetsTab.item as MoneyBudgets).contracts : null
    readonly property var bank: budgetsTab.item ? (budgetsTab.item as MoneyBudgets).bank : null
    readonly property var movements: movementsTab.item
    readonly property var moneyMail: mailTab.item
    readonly property var invoices: invoicesTab.item

    // Money ▸ Invoices, made now when it was not.
    function invoicesNow() {
        page.showTab(4)
        page.invoicesMade = true
        return invoicesTab.item
    }

    // A draft in the editor (a project's Make the invoice, a contact's Bill this client).
    function openInvoiceDraft(id) {
        const made = page.invoicesNow()
        if (made)
            (made as InvoicesTab).openDraft(id)
        else
            page.draftAsked = id
    }

    // An issued invoice in its pane (a link, a project's row).
    function openInvoice(number) {
        const made = page.invoicesNow()
        if (made)
            (made as InvoicesTab).openInvoice(number)
        else
            page.invoiceAsked = number
    }

    // What was asked of Money ▸ Invoices before it was made: done once it is.
    property string draftAsked: ""
    property string invoiceAsked: ""

    // The declaration view at `anchor` ("" today's): from the Porch's rows, from
    // Invoices (`from`, the tab its Back gives again; -1 none).
    function openDeclaration(anchor, from) {
        page.showTab(2)
        page.declarationFrom = from === undefined ? -1 : from
        Qt.callLater(() => {
            if (movementsTab.item)
                (movementsTab.item as MovementsTab).showDeclaration("", anchor || "")
        })
    }

    // The bank accounts in view: for the window's images.
    function showBank() {
        page.showTab(1)
        const made = page.budgetsNow()
        made.showItem(made.bankNow())
    }

    // What is coming in view, the month beside it on a computer: for the window's images.
    function showComing() {
        page.showTab(0)
        overview.showComing()
    }

    function showMonth() {
        overview.coming.month = !page.window.compact
        page.showComing()
    }

    // A contract shown, or started from a mail.
    function openContract(id) {
        page.showTab(1)
        const made = page.budgetsNow()
        const contracts = made.contractsNow()
        contracts.open(id)
        made.showItem(contracts)
    }

    function startContract(prefill) {
        page.showTab(1)
        page.contractsNow().start(prefill)
    }

    // A new budget on its side card where you are; from Add… (`fill`, `work::add_fill`), its title and its tie.
    function startBudget(fill) {
        page.window.openCard({ kind: "budget", making: true, fill: { title: fill ? fill.title || "" : "", tie: fill ? fill.tie || "" : "" } })
    }

    function openFirst() {
        if (page.view && page.view.budgets.length > 0)
            page.openId = page.view.budgets[0].id
    }

    // On a phone, the page's ⚙ is in the window's bar (main.qml), so that the tabs keep the
    // row's whole width; it opens `openSettings` below.
    readonly property bool barSettings: page.window.compact && page.openId === ""

    // The page's ⚙, open at one of its settings ("reminders.payment_days", from a link by
    // key: SettingDoor.qml), or closed.
    function openSettings(open, key) {
        page.settingsMade = true
        const button = moneySettingsHolder.item as SettingsButton
        if (button === null)
            return
        button.show(open)
        if (open && key)
            Qt.callLater(() => button.scrollTo(key))
    }

    // An act on a movement said: its effect, and whether the payee's next ones go there too, asked once.
    function acted(text, ask) {
        overview.said = text
        overview.asking = ask
    }

    ScrollView {
        id: opened

        visible: page.openId !== ""
        anchors.fill: parent
        anchors.margins: page.theme.gap
        // The links toolbar under it, fixed (the light cards).
        anchors.bottomMargin: page.theme.gap + (budgetToolbar.visible ? budgetToolbar.height : 0)
        contentWidth: availableWidth

        // A budget's movements read again: it keeps its place (another budget: from the top, BudgetDetail.qml).
        ListPlace {
            id: detailPlace

            view: opened
        }
        // Made with the first budget opened, then kept.
        Loader {
            id: detailLoader

            width: opened.availableWidth
            active: page.detailMade

            sourceComponent: Component {
                BudgetDetail {
                    sioul: page.sioul
                    theme: page.theme
                    window: page.window
                    budget: page.openId
                    place: detailPlace
                    onBack: page.openId = ""
                }
            }
        }
    }

    // The budget open's title, as its detail read it: the toolbar's thing.
    readonly property string openTitle: {
        const detail = detailLoader.item as BudgetDetail
        return detail !== null && detail.shown ? detail.shown.card.title : ""
    }

    // The links toolbar, fixed at the bottom of a budget open (the light cards, 15 December
    // 2026): Add, Link to…, Links; a budget is removed from its form (Edit), so Delete is
    // greyed here, with why.
    // Made only while a budget is open: the page keeps its objects few.
    Loader {
        id: budgetToolbar

        objectName: "budgetToolbar"
        active: page.openId !== ""
        visible: active
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom

        sourceComponent: Component {
            ThingActions {
                sioul: page.sioul
                theme: page.theme
                window: page.window
                source: page.openId !== "" ? { uri: "sioul:budget/" + encodeURIComponent(page.openId), kind: "budget", key: page.openId, title: page.openTitle } : null
                deleteWhy: page.sioul.text("budget-delete-where")
            }
        }
    }

    ColumnLayout {
        visible: page.openId === ""
        anchors.fill: parent
        anchors.margins: page.theme.gap
        spacing: page.theme.gap

        // The five tabs, across the page (Tabs.qml); on a phone, a row that scrolls
        // sideways when the names are wider than the screen.
        Tabs {
            id: moneyTabs

            readonly property var ids: ["overview", "budgets", "movements", "mail", "invoices"]

            objectName: "moneyTabs"
            name: page.sioul.text("ui-budgets")
            Layout.fillWidth: true
            // On a computer, room at its end for the page's ⚙ (`moneySettingsHolder`, below), outside the
            // part that scrolls; on a phone the ⚙ is in the page's bar (`barSettings`): the row keeps its width.
            rightPadding: page.window.compact ? 0 : moneySettingsHolder.width + 6
            theme: page.theme
            model: [{ id: "overview", text: page.sioul.text("money-tab-overview") }, { id: "budgets", text: page.sioul.text("money-tab-budgets") }, { id: "movements", text: page.sioul.text("money-tab-movements") }, { id: "mail", text: page.sioul.text("money-tab-mail") }, { id: "invoices", text: page.sioul.text("money-tab-invoices") }]
            current: moneyTabs.ids[page.tab] || "overview"
            onChosen: id => page.showTab(moneyTabs.ids.indexOf(id))
        }

        StackLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            currentIndex: page.tab

            MoneyOverview {
                id: overview

                sioul: page.sioul
                theme: page.theme
                window: page.window
                // On a phone a tab out of sight lets its rows go, made again when it shows.
                view: page.window.compact && page.tab !== 0 ? null : page.view
                onOpenBudget: id => page.openId = id
                onActed: (text, ask) => page.acted(text, ask)
                onNewBudget: page.startBudget(null)
            }
            // Never holds the window while it is made.
            Loader {
                id: budgetsTab

                active: page.budgetsMade
                asynchronous: true
                sourceComponent: MoneyBudgets {
                    sioul: page.sioul
                    theme: page.theme
                    window: page.window
                    view: page.window.compact && page.tab !== 1 ? null : page.view
                    onOpenBudget: id => page.openId = id
                }
            }
            Loader {
                id: movementsTab

                active: page.movementsMade
                sourceComponent: MovementsTab {
                    sioul: page.sioul
                    theme: page.theme
                    window: page.window
                    // The declaration's Back: the tab it was opened from (Invoices), else the movements.
                    onDeclarationClosed: {
                        if (page.declarationFrom >= 0)
                            page.tab = page.declarationFrom
                        page.declarationFrom = -1
                    }
                }
            }
            Loader {
                id: mailTab

                active: page.mailMade
                sourceComponent: MoneyMailTab {
                    sioul: page.sioul
                    theme: page.theme
                    window: page.window
                }
            }
            Loader {
                id: invoicesTab

                active: page.invoicesMade
                sourceComponent: InvoicesTab {
                    sioul: page.sioul
                    theme: page.theme
                    window: page.window
                    onDeclarationAsked: anchor => page.openDeclaration(anchor, 4)
                }
                onLoaded: {
                    const made = invoicesTab.item as InvoicesTab
                    if (page.draftAsked !== "")
                        made.openDraft(page.draftAsked)
                    else if (page.invoiceAsked !== "")
                        made.openInvoice(page.invoiceAsked)
                    page.draftAsked = ""
                    page.invoiceAsked = ""
                }
            }
        }
    }

    // The page's ⚙, at the end of the tabs' row on a computer, while no budget is open: the
    // reminder before a planned payment (`settings::for_view("money")`). On a phone it is
    // made only when the bar's ⚙ asks for it (`barSettings`): a phone counts its items.
    property bool settingsMade: !page.window.compact

    Loader {
        id: moneySettingsHolder

        active: page.settingsMade
        visible: page.openId === "" && !page.window.compact
        x: page.width - page.theme.gap - width
        y: page.theme.gap + (moneyTabs.height - height) / 2

        sourceComponent: Component {
            SettingsButton {
                sioul: page.sioul
                theme: page.theme
                view: "money"
            }
        }
    }
}

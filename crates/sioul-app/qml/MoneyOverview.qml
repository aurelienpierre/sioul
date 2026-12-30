// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Budgets page's Overview (docs/accounting.md, "The budgets page"; the
// money ledger's design §6), the tab the page always opens on and the only
// one that follows the hours: each account in a few sentences until its next
// income, when its bank's file was last read; what "left for everyday
// spending" means, once; the one chart, named after its account, whose name
// chooses another; what the hour leaves out, in words; each budget in words,
// a declaring one with its turnover; what is coming, week by week. No
// percentage, no colour, no bar; a shortfall on an account always shows.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ScrollView {
    id: overview

    required property var sioul
    required property var theme
    required property var window
    // The page's view (`view::BudgetsView`).
    property var view: null
    // What an act on a movement did, and the question asked once ({payee, budget, title, way}).
    property string said: ""
    property var asking: null
    // The account whose chart is drawn; "" for the first.
    property string chartAccount: ""
    readonly property var chart: {
        const charts = overview.view && overview.view.charts ? overview.view.charts : []
        return charts.find(c => c.account === overview.chartAccount) || (charts.length > 0 ? charts[0] : null)
    }
    readonly property alias coming: coming

    // A budget opened: its ledger and its balance.
    signal openBudget(string id)
    // An act's effect, and its question, said here.
    signal acted(string text, var ask)
    signal newBudget

    contentWidth: availableWidth
    // Said here: a ScrollView with two items in it (the column, the menu made later) finds no
    // height of its own, and does not scroll.
    contentHeight: column.implicitHeight

    // An account read, a budget added or deleted: the page keeps its place (ListPlace.qml).
    ListPlace {
        id: overviewPlace

        view: overview
    }
    property var accounts: []
    property var budgets: []
    onViewChanged: overview.take()
    Component.onCompleted: overview.take()
    function take() {
        overviewPlace.keep(() => {
            overview.accounts = overview.view && overview.view.accounts ? overview.view.accounts : []
            overview.budgets = overview.view ? overview.view.budgets : []
        })
    }

    // What is coming in view, for the window's images.
    function showComing() {
        const flick = overview.contentItem as Flickable
        if (flick)
            flick.contentY = Math.max(0, Math.min(coming.y - 8, flick.contentHeight - flick.height))
    }

    ColumnLayout {
        id: column

        width: overview.availableWidth
        spacing: overview.theme.gap

        RowLayout {
            id: headBar

            Layout.fillWidth: true

            Label {
                Layout.fillWidth: true
                text: overview.view ? overview.view.title : overview.sioul.text("ui-budgets")
                textFormat: Text.PlainText
                font.pixelSize: 22
                elide: Text.ElideRight
                color: overview.theme.text
            }
            // Budgets by area, as Mail's: as the hours say, until you tick others.
            // Not made on a phone, whose own filter is under the title.
            Loader {
                visible: overview.view !== null && !!overview.view.filter && !overview.window.compact
                active: !overview.window.compact

                sourceComponent: AreaDrop {
                    objectName: "budgetAreas"
                    view: "budgets"
                    sioul: overview.sioul
                    theme: overview.theme
                    shown: overview.view ? overview.view.filter : null
                    onTicked: areas => overview.sioul.tickBudgetAreas(areas)
                    onHoursKept: overview.sioul.budgetAreasAsHours()
                }
            }
            ManualButton {
                visible: !overview.window.compact
                sioul: overview.sioul
                theme: overview.theme
                about: overview.sioul.text("ui-budgets")
                place: "budgets#in-short"
            }
            // New budget, in words: here on a computer; on a phone, the same button
            // under the title, beside the filter (one button moved, not two made: the
            // phone's page keeps within its budget of objects, tst_coming.qml).
            Button {
                parent: overview.window.compact ? phoneBar : headBar
                text: overview.sioul.text("budget-new")
                icon.name: "list-add"
                icon.color: overview.theme.text
                onClicked: overview.newBudget()
            }
        }
        // On a phone, the filter and New budget, in words, under the title: within 412 points.
        RowLayout {
            id: phoneBar

            visible: overview.window.compact
            Layout.fillWidth: true
            spacing: 8

            AreaDrop {
                objectName: "budgetAreasPhone"
                view: "budgets"
                visible: overview.view !== null && !!overview.view.filter
                sioul: overview.sioul
                theme: overview.theme
                shown: overview.view ? overview.view.filter : null
                onTicked: areas => overview.sioul.tickBudgetAreas(areas)
                onHoursKept: overview.sioul.budgetAreasAsHours()
            }
        }
        Label {
            visible: overview.view === null
            Layout.fillWidth: true
            text: overview.sioul.text("ui-no-budgets")
            wrapMode: Text.Wrap
            color: overview.theme.muted
        }

        // Each account shown, from one income to the next, in a few sentences,
        // then when its bank's file was last read.
        Repeater {
            model: overview.accounts

            delegate: ColumnLayout {
                id: account

                required property var modelData
                readonly property string placeKey: "account:" + (account.modelData.id || account.modelData.name || "")

                objectName: "aheadAccount"
                Layout.fillWidth: true
                spacing: 2

                Label {
                    Layout.fillWidth: true
                    text: account.modelData.title
                    textFormat: Text.PlainText
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                    color: overview.theme.text
                }
                Repeater {
                    model: account.modelData.sentences

                    delegate: Label {
                        required property string modelData

                        Layout.fillWidth: true
                        text: modelData
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: overview.theme.text
                    }
                }
                Label {
                    objectName: "accountFresh"
                    visible: (account.modelData.fresh || []).length > 0
                    Layout.fillWidth: true
                    text: (account.modelData.fresh || []).join(" ")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: overview.theme.muted
                }
            }
        }
        // What "left for everyday spending" means, once.
        Label {
            objectName: "leftMeaning"
            visible: overview.view !== null && !!overview.view.left_meaning
            Layout.fillWidth: true
            text: overview.view && overview.view.left_meaning ? overview.view.left_meaning : ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.pixelSize: 13
            color: overview.theme.muted
        }
        // The one chart, named after its account; with several, its name is a
        // button that chooses another, else words (a button keeps an outline).
        Label {
            visible: overview.chart !== null && !chartName.enabled
            text: overview.chart ? overview.chart.name : ""
            textFormat: Text.PlainText
            color: overview.theme.text
        }
        Button {
            id: chartName

            objectName: "chartName"
            visible: overview.chart !== null && chartName.enabled
            flat: true
            text: overview.chart ? overview.theme.plain(overview.chart.name) + "  ▾" : ""
            enabled: overview.view !== null && (overview.view.charts || []).length > 1
            Accessible.name: overview.sioul.text("ahead-chart-choose")
            ToolTip.visible: hovered && enabled
            ToolTip.text: overview.sioul.text("ahead-chart-choose")
            ToolTip.delay: 300
            onClicked: chartMenu.now().popup(chartName, 0, chartName.height)
        }
        AheadChart {
            objectName: "aheadChart"
            visible: overview.chart !== null
            Layout.fillWidth: true
            Layout.preferredHeight: overview.window.compact ? 120 : 150
            theme: overview.theme
            shown: overview.chart
        }
        // What the hour leaves out, in words; never how many.
        Repeater {
            model: overview.view && overview.view.left_out ? overview.view.left_out : []

            delegate: Label {
                required property string modelData

                Layout.fillWidth: true
                text: modelData
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: overview.theme.muted
            }
        }
        // What an act on a movement did, and the question asked once.
        Label {
            visible: overview.said !== ""
            Layout.fillWidth: true
            text: overview.said
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: overview.theme.text
        }
        Loader {
            visible: active
            active: overview.asking !== null
            Layout.fillWidth: true

            sourceComponent: Flow {
                spacing: 8

                Label {
                    width: Math.min(implicitWidth, parent.width)
                    text: overview.asking ? overview.sioul.textArgs("moved-ask", JSON.stringify({ payee: overview.asking.payee, budget: overview.asking.title })) : ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: overview.theme.text
                }
                Button {
                    text: overview.sioul.text("moved-ask-yes")
                    onClicked: {
                        const a = overview.asking
                        overview.asking = null
                        overview.said = overview.sioul.decidePayee(a.payee, a.budget, a.way, true)
                    }
                }
                Button {
                    flat: true
                    text: overview.sioul.text("moved-ask-no")
                    onClicked: {
                        const a = overview.asking
                        overview.asking = null
                        overview.said = overview.sioul.decidePayee(a.payee, a.budget, a.way, false)
                    }
                }
            }
        }

        // The budgets the hour shows, each in words.
        Repeater {
            model: overview.budgets

            delegate: Panel {
                id: budgetCard

                required property var modelData
                readonly property string placeKey: "budget:" + budgetCard.modelData.id

                objectName: "overviewBudget"
                Layout.fillWidth: true
                theme: overview.theme

                ColumnLayout {
                    anchors.fill: parent
                    spacing: 10

                    // Its name and period, cut within the card, never widening it past a
                    // phone's screen; Open in words. (No icon before its name: the same on
                    // every card, it said nothing, and a phone's page keeps within its
                    // budget of objects, tst_coming.qml.)
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8
                        // Its whole name while the row has room (the period gives way first), then cut.
                        Label {
                            Layout.minimumWidth: 0
                            text: budgetCard.modelData.title
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            font.pixelSize: 17
                            font.weight: Font.DemiBold
                            color: overview.theme.text
                        }
                        Label {
                            Layout.fillWidth: true
                            Layout.preferredWidth: 0
                            text: budgetCard.modelData.period
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: overview.theme.muted
                        }
                        // Its ledger and its balance.
                        Button {
                            flat: true
                            text: overview.sioul.text("ui-open")
                            icon.name: "view-financial-account"
                            icon.color: overview.theme.text
                            onClicked: overview.openBudget(budgetCard.modelData.id)
                        }
                    }

                    // The budget in words: what is paid, what is still to come, what is left.
                    Repeater {
                        model: budgetCard.modelData.words

                        delegate: Label {
                            required property string modelData

                            Layout.fillWidth: true
                            Layout.preferredWidth: 0
                            text: modelData
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: overview.theme.text
                        }
                    }
                    // A work budget that declares: its turnover this quarter, and when to declare it.
                    Label {
                        objectName: "budgetDeclare"
                        visible: !!budgetCard.modelData.declare
                        Layout.fillWidth: true
                        text: budgetCard.modelData.declare || ""
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: overview.theme.text
                    }
                    // How its period should end, in one sentence, with the reserve that covers it:
                    // in words alone (an up or down arrow read as a fold), a shortfall in the
                    // warmer tone. The Budgets tab's list keeps a sign before each line.
                    Label {
                        Layout.fillWidth: true
                        // It wraps in the card's width: its own, unwrapped, asks for none.
                        Layout.preferredWidth: 0
                        text: budgetCard.modelData.verdict
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: budgetCard.modelData.mood === "short" ? overview.theme.warm : overview.theme.text
                    }
                }
            }
        }

        // What is coming, week by week; the month on demand beside it.
        ComingSection {
            id: coming

            objectName: "comingSection"
            visible: overview.view !== null
            Layout.fillWidth: true
            sioul: overview.sioul
            theme: overview.theme
            window: overview.window
            view: overview.view
            onSaid: (text, ask) => overview.acted(text, ask)
        }

        Item {
            Layout.preferredHeight: overview.theme.gap
        }
    }

    // The accounts whose balance ahead can be drawn.
    Later {
        id: chartMenu

        sourceComponent: Component {
            SioulMenu {
                id: chooser

                Instantiator {
                    model: overview.view && overview.view.charts ? overview.view.charts : []

                    delegate: MenuItem {
                        required property var modelData

                        text: overview.theme.plain(modelData.name)
                        checkable: true
                        checked: overview.chart !== null && overview.chart.account === modelData.account
                        onTriggered: overview.chartAccount = modelData.account
                    }
                    onObjectAdded: (index, item) => chooser.insertItem(index, item)
                    onObjectRemoved: (index, item) => chooser.removeItem(item)
                }
            }
        }
    }
}

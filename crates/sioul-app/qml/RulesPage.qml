// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Rules page (docs/rules.md, "The view"): the last place of the menu,
// after Supplies, on computers and phones. Rules say what Sioul does by
// itself when something happens, across mail, agenda, tasks and calls (the
// links between things are kept apart, in the data model); they are one of Sioul's central features, so they have a place
// of their own rather than a tab in Settings (the owner's word of 5
// December 2026). The page opens calm: its name, one sentence saying what
// rules do, then the table (RulesTab.qml) with everything it does: several
// rows chosen and their bar, a row's menu, "Add a rule…" and its presets.
// Every door that led to Settings ▸ Rules before (a link `settings:rules`,
// a notice, a project's retired route, the guide) opens this page
// (SettingDoor.qml); Settings has no tab for them.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Item {
    id: page

    required property var sioul
    required property var theme
    required property var window

    // The table, once made (the window's pictures and tests).
    readonly property alias table: rulesTable

    // Further down by a part of the page (the window's pictures).
    function scrollBy(part) {
        const bar = scroll.ScrollBar.vertical
        bar.position = Math.max(0, Math.min(1 - bar.size, bar.position + part))
    }

    // Let go after a while unseen (PageKeeper.qml): made again with what its table showed and
    // the place in the page, held in the keeper's memory (never written).
    function keptState() {
        return { table: rulesTable.shownState(), scroll: rulesScroll.place() }
    }
    function restoreState(state) {
        if (!state)
            return
        rulesTable.showState(state.table)
        rulesScroll.restore(state.scroll)
    }
    KeptScroll {
        id: rulesScroll

        sioul: page.sioul
        writes: false
        view: scroll
    }

    // Shown again: the table read again, made off the window's thread.
    onVisibleChanged: {
        if (page.visible)
            rulesTable.reload()
    }

    ScrollView {
        id: scroll

        anchors.fill: parent
        anchors.margins: page.theme.gap
        contentWidth: availableWidth
        clip: true

        // A table: the whole width (PageColumn.qml, `wide`).
        PageColumn {
            id: column

            theme: page.theme
            room: scroll.availableWidth
            wide: true
            spacing: 8

            RowLayout {
                Layout.fillWidth: true
                spacing: 4

                Label {
                    objectName: "rulesPageTitle"
                    Layout.fillWidth: true
                    text: page.sioul.text("ui-rules")
                    font.pixelSize: 22
                    elide: Text.ElideRight
                    color: page.theme.text
                    Accessible.role: Accessible.Heading
                }
                ManualButton {
                    visible: !page.theme.compact
                    sioul: page.sioul
                    theme: page.theme
                    about: page.sioul.text("ui-rules")
                    place: "rules#in-short"
                }
            }
            // One sentence saying what rules do (the table's first line), then the table.
            RulesTab {
                id: rulesTable

                sioul: page.sioul
                theme: page.theme
                window: page.window
            }
        }
    }
}

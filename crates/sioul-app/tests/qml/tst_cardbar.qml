// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Every card's bar (CardBar.qml; the event card's design, step 1), its title
// (CardTitle.qml) and its category's picker (CategoryPicker.qml): the bar's
// order (« ‹ » or the type's mark, the kind's actions, ✕ last), the type's
// word gone on a phone, ✕ closing its own card and nothing else; the title at
// one size, two lines once scrolled, a tap writing it only where it may; the
// picker's lines filtered by what is typed. Fiction only. Run by
// tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 520
    height: 600

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
    }

    Component {
        id: barComponent

        CardBar {
            width: 488
            sioul: mock
            theme: testTheme
            typeKind: "event"

            Button {
                objectName: "act"
                text: "Itinéraire"
            }
        }
    }

    Component {
        id: titleComponent

        CardTitle {
            width: 300
            sioul: mock
            theme: testTheme
        }
    }

    Component {
        id: pickerComponent

        CategoryPicker {
            width: 300
            sioul: mock
            theme: testTheme
            prefix: "event"
            categories: ["Santé", "Chorale", "Véhicule"]
        }
    }

    function find(item, name) {
        if (!item)
            return null
        if (item.objectName === name)
            return item
        for (let i = 0; i < item.children.length; ++i) {
            const found = find(item.children[i], name)
            if (found)
                return found
        }
        return null
    }

    function leftOf(item, bar) {
        return item.mapToItem(bar, 0, 0).x
    }

    TestCase {
        name: "cardbar"
        when: windowShown

        function test_the_bars_order_and_its_cross_last() {
            const bar = createTemporaryObject(barComponent, root)
            waitForRendering(bar)
            const mark = find(bar, "cardType")
            const act = find(bar, "act")
            const close = find(bar, "cardClose")
            verify(mark.visible, "the type's mark")
            verify(!find(bar, "barBack").visible, "no « ‹ » unless opened from another card")
            compare(find(bar, "cardTypeWord").text, "chain-kind-event")
            verify(root.leftOf(mark, bar) < root.leftOf(act, bar), "the mark first")
            verify(root.leftOf(act, bar) < root.leftOf(close, bar), "the actions before ✕")
            verify(bar.width - (root.leftOf(close, bar) + close.width) < 1, "✕ last, at the right edge")
        }

        function test_back_stands_in_the_marks_place() {
            const bar = createTemporaryObject(barComponent, root, { backShown: true, backText: "Dentist" })
            waitForRendering(bar)
            verify(find(bar, "barBack").visible, "« ‹ Dentist »")
            verify(!find(bar, "cardType").visible, "no mark beside it")
            compare(find(bar, "barBack").Accessible.name, "ui-back: Dentist")
            let back = 0
            bar.backAsked.connect(() => back += 1)
            find(bar, "barBack").clicked()
            compare(back, 1)
        }

        // The grey line goes as the body scrolls: Qt then gave the title as the HTML it had made of
        // it ("<!DOCTYPE HTML…"; seen in 0.7.0 on a task with time spent, 30 December 2026).
        function test_the_title_stays_its_words_as_the_grey_line_comes_and_goes() {
            const title = createTemporaryObject(titleComponent, root, { words: "Two <b> layouts", extra: "2 h spent" })
            waitForRendering(title)
            for (let i = 0; i < 2; ++i) {
                compare(title.getText(0, title.length).replace(/\u00a0/g, " "), "Two <b> layouts  2 h spent")
                title.extra = ""
                compare(title.text, "Two <b> layouts")
                compare(title.getText(0, title.length), "Two <b> layouts")
                title.extra = "2 h spent"
            }
            title.extra = ""
            title.words = "Another"
            compare(title.text, "Another", "still follows its words")
        }

        function test_the_cross_closes_its_card_and_nothing_else() {
            const bar = createTemporaryObject(barComponent, root, { backShown: true, backText: "Dentist" })
            let closed = 0
            let back = 0
            bar.closeAsked.connect(() => closed += 1)
            bar.backAsked.connect(() => back += 1)
            find(bar, "cardClose").clicked()
            compare(closed, 1, "✕ closes")
            compare(back, 0, "and never goes back")
        }

        function test_a_phone_keeps_the_types_icon_alone() {
            const bar = createTemporaryObject(barComponent, root, { compact: true })
            verify(find(bar, "cardType").visible)
            verify(find(bar, "cardTypeIcon").visible, "its icon")
            verify(!find(bar, "cardTypeWord").visible, "no word on a phone")
        }

        function test_the_title_at_one_size_two_lines_once_scrolled() {
            const title = createTemporaryObject(titleComponent, root, { words: "Rendez-vous chez la dentiste pour le contrôle de l'année, avec la radio et le détartrage prévus depuis le printemps" })
            compare(title.font.pixelSize, 19, "one size on every card")
            compare(title.textFormat, TextEdit.PlainText, "others' words stay plain")
            verify(title.implicitHeight > title.twoLines, "the whole title is longer than two lines")
            compare(title.height, title.implicitHeight, "whole at the top")
            title.scrolled = true
            compare(title.height, title.twoLines, "two lines at most once scrolled")
            compare(title.Accessible.role, Accessible.Heading)
        }

        function test_the_titles_grey_line_is_never_copied() {
            const title = createTemporaryObject(titleComponent, root, { words: "Piano <b>", extra: "12 min spent" })
            compare(title.textFormat, TextEdit.RichText)
            compare(title.copied, "Piano <b>", "Copy takes the title alone")
            verify(title.text.indexOf("Piano &lt;b&gt;") >= 0, "the title escaped")
            compare(title.Accessible.name, "Piano <b>, 12 min spent")
        }

        function test_a_tap_writes_the_title_only_where_it_may() {
            const title = createTemporaryObject(titleComponent, root, { words: "Piano" })
            let asked = 0
            title.writeAsked.connect(() => asked += 1)
            mouseClick(title)
            compare(asked, 0, "not writable: a tap selects")
            title.writable = true
            mouseClick(title)
            compare(asked, 1, "writable: a tap writes it")
        }

        function test_the_picker_filters_and_offers_to_create() {
            const picker = createTemporaryObject(pickerComponent, root)
            let chosen = []
            picker.chosen.connect((name, at) => chosen = [name, at])
            picker.ask(root, 2)
            tryVerify(() => picker.opened)
            const field = find(picker.contentItem, "eventCategoryField")
            field.text = "ch"
            compare(picker.found, ["Chorale"], "what is typed filters")
            verify(find(picker.contentItem, "eventCategoryCreate").visible, "« Créer « ch » » for a new name")
            field.text = "Chorale"
            verify(!find(picker.contentItem, "eventCategoryCreate").visible, "no « Créer » for a name in use")
            verify(!find(picker.contentItem, "eventCategoryNone").visible, "nothing to take away")
            field.accepted()
            compare(chosen, ["Chorale", 2], "the pill it was opened from")
            picker.offerNone = true
            picker.ask(root, 0)
            tryVerify(() => picker.opened)
            verify(find(picker.contentItem, "eventCategoryNone").visible, "« Sans catégorie »")
            find(picker.contentItem, "eventCategoryNone").clicked()
            compare(chosen, ["", 0])
        }
    }
}

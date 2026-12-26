// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The window's font (Settings ▸ Display ▸ « Police », `reading.face`): Atkinson
// Hyperlegible Next or OpenDyslexic, which Sioul carries, chosen, every text of a page in a
// window of Sioul's is drawn in it at once (its controls, its popups, a rail's name, long
// text with no font of its own); the system's chosen again, the system's font again. The
// fonts come from the window's folder, as lib.rs `add_face` adds them from its resources
// (the runner has none). Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 800

    FontLoader {
        id: atkinson

        source: "../../fonts/AtkinsonHyperlegibleNext-Regular.ttf"
    }
    FontLoader {
        id: dyslexic

        source: "../../fonts/OpenDyslexic-Regular.otf"
    }

    Theme {
        id: faceTheme

        compact: true
        touch: true
    }

    QtObject {
        id: mock

        property string status: ""

        function text(key) { return key }
        function textWith(key, name, value) { return key }
        function viewFlag(name) { return false }
        function setViewFlag(name, on) {}
        function setSetting(key, value) { return "" }
        function changeSetting(key, shown, value) { return "" }
    }

    Component {
        id: windowMaker

        SioulWindow {
            id: shown

            property alias row: row
            property alias rail: rail
            property alias longText: longText

            theme: faceTheme
            width: 412
            height: 800
            visible: true

            Column {
                width: parent.width
                spacing: 8

                // The setting itself, as Settings ▸ Display shows it (SettingRow.qml, kind "choice").
                SettingRow {
                    id: row

                    width: parent.width
                    sioul: mock
                    theme: faceTheme
                    setting: ({ key: "reading.face", kind: "choice", label: "Police", help: "Celle de toute la fenêtre, sur cet appareil.", value: "system",
                                choices: [{ value: "system", label: "Celle du système" }, { value: "atkinson", label: "Atkinson Hyperlegible Next" }, { value: "opendyslexic", label: "OpenDyslexic" }] })
                }
                // A place of the rail, its name shown (a plain Text of its own).
                RailButton {
                    id: rail

                    theme: faceTheme
                    iconName: "go-home"
                    name: "Porche"
                    named: true
                    width: 200
                }
                // Long text with no font of its own (Description.qml's, DayReview.qml's way).
                TextEdit {
                    id: longText

                    width: parent.width
                    text: "Une note longue, lue en entier."
                    font.family: faceTheme.readingFamily || faceTheme.windowFamily || font.family
                }
            }
        }
    }

    TestCase {
        name: "Face"
        when: windowShown

        function cleanup() {
            faceTheme.windowFamily = ""
            faceTheme.readingFamily = ""
        }

        function walk(item, found) {
            if (!item || item.visible === false)
                return found
            found.push(item)
            for (const kid of item.children || [])
                walk(kid, found)
            if (item.contentItem && item.contentItem !== item && (item.children || []).indexOf(item.contentItem) < 0)
                walk(item.contentItem, found)
            return found
        }

        // Every text of the window that says something: its words and the family it is drawn in.
        function texts(win) {
            return walk(win.contentItem, []).filter(i => i.fontInfo !== undefined && typeof i.text === "string" && i.text !== "" && i.width > 0)
        }

        function test_the_setting_changes_the_window_s_font_data() {
            return [{ tag: "Atkinson Hyperlegible Next", family: "Atkinson Hyperlegible Next", loader: "atkinson" }, { tag: "OpenDyslexic", family: "OpenDyslexic", loader: "dyslexic" }]
        }
        function test_the_setting_changes_the_window_s_font(data) {
            const loader = data.loader === "atkinson" ? atkinson : dyslexic
            tryCompare(loader, "status", FontLoader.Ready)
            compare(loader.name, data.family, "the family its file gives, as lib.rs `FACES` names it")
            const win = createTemporaryObject(windowMaker, root)
            verify(win !== null)
            waitForRendering(win.contentItem)
            const before = texts(win)
            verify(before.length >= 3, "the setting's words, the choice shown, the rail's name")
            const system = before[0].fontInfo.family
            verify(before.every(t => t.fontInfo.family !== data.family), "the system's font before")
            faceTheme.windowFamily = data.family
            waitForRendering(win.contentItem)
            const after = texts(win)
            compare(after.length, before.length)
            for (const t of after)
                compare(t.fontInfo.family, data.family, "« " + t.text + " » in the chosen font")
            verify(after.some(t => t.text === "Porche") && after.some(t => t.text === "Police"), after.map(t => t.text).join(" | "))
            compare(win.longText.font.family, data.family, "long text with no font of its own follows it")
            // Long text with a font of its own keeps it.
            faceTheme.readingFamily = "monospace"
            compare(win.longText.font.family, "monospace")
            faceTheme.readingFamily = ""
            // The system's again: the system's font again.
            faceTheme.windowFamily = ""
            waitForRendering(win.contentItem)
            for (const t of texts(win))
                verify(t.fontInfo.family !== data.family, "« " + t.text + " » back in the system's font")
            compare(texts(win)[0].fontInfo.family, system)
        }

        // The controls' height follows the font (Theme.qml `controlMetrics`): a head's line holds it.
        function test_the_controls_height_follows_the_font() {
            tryCompare(dyslexic, "status", FontLoader.Ready)
            const system = faceTheme.controlMetrics.height
            faceTheme.windowFamily = "OpenDyslexic"
            compare(faceTheme.controlMetrics.font.family, "OpenDyslexic")
            verify(faceTheme.controlMetrics.height !== system || faceTheme.controlHeight >= 32, "measured in the chosen font")
            faceTheme.windowFamily = ""
            compare(faceTheme.controlMetrics.height, system)
        }
    }
}

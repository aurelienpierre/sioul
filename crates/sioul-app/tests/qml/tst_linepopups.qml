// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Every pop-up opened from the status line lies inside the window
// (LinePopup.qml, NowCard.qml; a phone's report of 15 December 2026: the
// weather's pop-up, opened from the bottom line at 412 points, was drawn
// shifted left, half off the screen, and ran down to the line). On a
// stand-in for Sioul and for the window: a phone's window, 412×891, its line
// at the bottom, where each pop-up is a sheet across the window above the
// line; a narrow computer window, 700×600, its line at the top as the title
// bar, each pop-up under it, moved in from the edges. The weather's (with the
// air), the sounds' and the card « Maintenant ». Taller than the room, a
// pop-up scrolls inside. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 891

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property string status: ""
        property string undoLine: ""
        // The accounts as the backend gives them (`view::accounts`): each its last sync's line.
        property string accounts: "[]"
        // A background sync's line (backend.rs `set_status_background`): that very line, set
        // right before the status, in the same step.
        property string statusBackground: ""
        property bool realtime: false
        property bool keyboard: false
        property string forecast: ""
        property string placesFound: ""
        function text(key) { return key }
        function textWith(key, name, value) { return key + ": " + value }
        function textArgs(key, args) { return key }
        function textCounted(key, n) { return key }
        function reachCard() { return JSON.stringify({ now: ["Work until 12:30."], held: "", talks: [], realtime: false, screening: "", calls: { shown: false, through: false, line: "" } }) }
        function calmSounds() { return "[]" }
        function findPlaces(name) {}
        function setWeatherPlace(name, latitude, longitude) {}
        function pauseNow() {}
        // A writer's refusal said in the window's words (review 40 R40-3), answered later, as
        // the backend does off the window's thread: waiting at once (no key, no line), then its
        // key. A file the sharing carries (ties) never offers « Set it aside » (review 41 R41-1).
        property var setAside: []
        // The connection log's last rows, as the backend gives them ("connections").
        property var connections: []
        signal answered(string key, string answer)
        function ask(kind, args) { return kind === "connections" ? JSON.stringify(connections) : "" }
        function writtenKit(asked) { return JSON.stringify({ call: JSON.parse(asked).uid === "zz-call" }) }
        property string unreadableAnswer: ""
        property var asked: []
        function askUnreadable(line) {
            asked = asked.concat([line])
            const refused = line.indexOf("does not read") >= 0
            unreadableAnswer = refused ? JSON.stringify({ of: line, key: "", line: "" }) : ""
            if (refused)
                Qt.callLater(() => {
                    const key = line.indexOf("/links.toml") >= 0 ? "file-unreadable-kept" : "file-unreadable"
                    unreadableAnswer = JSON.stringify({ of: line, key: key, line: key })
                })
        }
        function setAsideUnreadable(line) { setAside = setAside.concat([line]) }
    }

    // The air moderate, a pollen high: the fullest pop-up, the wind, the air and a raindrop with each hour, the line for effort under them.
    readonly property var air: ({ band: "moderate", index: 45, short: "Air: moderate", effort: "Outdoor effort: moderate air now, high grass pollen this evening.", matters: true, mostly: "Mostly fine particles (PM2.5).", main: "pm2_5", credit: "Air quality by Open-Meteo.com, generated using Copernicus Atmosphere Monitoring Service information 2026" })

    function slot(label) {
        return { label: label, icon: "weather-clouds-symbolic", temperature: "6°", rain: "20 %", rain_said: "Chance of rain: 20 %", words: "Overcast", wind: { text: "15 – 30 km/h, from the northwest", gusts: "gusts 60 km/h", said: "Wind", to: 135, calm: false }, air: "Air: moderate", air_band: "moderate" }
    }

    readonly property string forecast: JSON.stringify({
        place: "Saint-Jean-de-Maurienne, Auvergne-Rhône-Alpes, France",
        credit: "Weather data by Open-Meteo.com",
        air_on: true,
        view: {
            now: root.slot("Now"),
            hours: [root.slot("11:00"), root.slot("12:00"), root.slot("13:00"), root.slot("14:00")],
            parts: [root.slot("This evening"), root.slot("Tonight"), root.slot("Tomorrow morning"), root.slot("Tomorrow afternoon")],
            air: root.air
        }
    })

    QtObject {
        id: shell

        property bool compact: true
        property var moment: ({ quiet: false, time: "work", reason: "working", line: "", meal: { offered: false, choices: [] }, dnd: { on: false, state: "usual", reachable: null, paused: false, details: [] }, dnd_short: "", now: { short: "Work until 12:30", then: "Work until 12:30, then lunch", kind: "work", by_you: false, next: "Meal until 13:15", work: [], lengths: false, free: true, free_after: "", done: true, back: "", eat_until: "", everywhere: true } })
        property var offer: ({ kind: "", line: "", button: "" })
        readonly property var pauses: ({ nothing: false, usual_end: "", moved_end: "", can_keep: false })
        property var undoMore: null
        property var everyDay: null
        property var undoShow: null
        property string lastDone: ""
        property var confirmed: []
        function confirmCall(uid) { confirmed = confirmed.concat([uid]) }
        property string lastDoneSaid: ""
        property var lastDoneSupplies: null
        property var lastDoneMinutes: null
        property var asked: []
        function timeSpent(anchor, uid, minutes) { shell.asked = shell.asked.concat([[uid, minutes]]) }
        function howWasIt(uid) {}
        property string freeSaid: ""
        property var menuAt: null
        function setFreeTime(on) {}
        function reviewDay(kind) {}
    }

    Component {
        id: lineComponent

        StatusLine {
            window: shell
            sioul: mock
            theme: testTheme
        }
    }

    // Counts a property's changes on a line made in a test (the bar's room: the page's jumps).
    Component {
        id: spyComponent

        SignalSpy {}
    }

    Component {
        id: troubleComponent

        AccountTrouble {}
    }

    TestCase {
        name: "LinePopups"
        when: windowShown

        function init() {
            mock.forecast = root.forecast
        }

        function cleanup() {
            root.width = 412
            root.height = 891
        }

        // A phone's window, its line at the bottom; or a narrow computer's, its line on top.
        function made(phone) {
            root.width = phone ? 412 : 700
            root.height = phone ? 891 : 600
            shell.compact = phone
            const line = createTemporaryObject(lineComponent, root, { width: root.width, atTop: !phone })
            line.height = line.implicitHeight
            line.y = phone ? root.height - line.height : 0
            waitForRendering(line)
            return line
        }

        // The pop-up's rectangle inside the window, and on the line's side of it, never over it.
        function inside(popup, line, phone, what) {
            tryVerify(() => popup.opened, 2000, what + ": opened")
            waitForRendering(popup.contentItem)
            wait(50)
            const box = popup.contentItem.parent.mapToItem(root, 0, 0)
            const left = popup.x
            const top = popup.y
            verify(left >= 0 && left + popup.width <= root.width + 0.5, what + ": across " + left + " to " + (left + popup.width) + " in " + root.width)
            verify(top >= 0 && top + popup.height <= root.height + 0.5, what + ": down " + top + " to " + (top + popup.height) + " in " + root.height)
            if (phone) {
                verify(top + popup.height <= line.y + 0.5, what + ": above the line, " + (top + popup.height) + " over " + line.y)
                verify(popup.width >= root.width - 2 * testTheme.gap - 0.5, what + ": a sheet across the window, " + popup.width)
            } else {
                verify(top >= line.y + line.height - 0.5, what + ": under the title bar")
            }
            verify(popup.height > 100, what + ": its height " + popup.height)
        }

        // Tasks-availability T6 (§4.5): « Fait » says its minutes on the line, « environ 20 min »
        // from its estimate, « 25 min » measured, « Noter le temps… » with none; a press opens
        // « Temps passé » for that task; nothing is asked.
        function test_done_says_its_minutes_measured_or_about() {
            const line = made(false)
            const all = (item, out) => {
                out = out || []
                for (let i = 0; i < (item.children || []).length; ++i) {
                    out.push(item.children[i])
                    all(item.children[i], out)
                }
                return out
            }
            mock.status = "task-done-said"
            shell.lastDoneSaid = "task-done-said"
            shell.lastDoneMinutes = { uid: "zz-shop", minutes: 20, measured: false }
            shell.lastDone = "zz-shop"
            const button = () => all(line).filter(i => i.objectName === "lineDoneMinutes")[0]
            tryVerify(() => button() && button().visible, 2000, "the minutes beside « Fait »")
            compare(button().text, "done-minutes-about: 20")
            button().chosen()
            compare(shell.asked, [["zz-shop", 20]])
            shell.lastDoneMinutes = { uid: "zz-shop", minutes: 25, measured: true }
            compare(button().text, "done-minutes-measured: 25")
            shell.lastDoneMinutes = { uid: "zz-shop", minutes: 0, measured: false }
            compare(button().text, "done-minutes-note", "no estimate: the time to note")
            shell.lastDone = ""
            shell.lastDoneMinutes = null
            mock.status = ""
            shell.asked = []
        }

        // A call done says « Confirm in writing » beside « Fait » (docs/written-kit.md); another
        // task done says nothing of it.
        function test_a_call_done_offers_to_confirm_it_in_writing() {
            const line = made(false)
            const all = (item, out) => {
                out = out || []
                for (let i = 0; i < (item.children || []).length; ++i) {
                    out.push(item.children[i])
                    all(item.children[i], out)
                }
                return out
            }
            const button = () => all(line).filter(i => i.objectName === "lineConfirmCall")[0]
            mock.status = "task-done-said"
            shell.lastDoneSaid = "task-done-said"
            shell.lastDone = "zz-call"
            tryVerify(() => button() && button().visible, 2000, "the button beside « Fait »")
            compare(button().text, "call-confirm")
            button().chosen()
            compare(shell.confirmed, ["zz-call"])
            shell.lastDone = "zz-shop"
            tryVerify(() => !button().visible, 2000, "no call")
            shell.lastDone = ""
            mock.status = ""
        }

        // A follow-up beside Undo that says its own words (« Autre jour… » of a routine just added)
        // shows them on a phone too, within the screen, and goes once the line is another.
        function test_a_follow_up_says_its_words_on_a_phone() {
            const line = made(true)
            const said = "« Changer les draps » ajoutée, première fois samedi 9 janvier."
            let shown = 0
            mock.status = said
            mock.undoLine = said
            shell.undoShow = { line: said, words: "Autre jour…", icon: "view-calendar-day", show: () => shown += 1 }
            const find = item => {
                for (const child of item.children || []) {
                    const found = child.objectName === "lineShowIt" ? child : find(child)
                    if (found)
                        return found
                }
                return null
            }
            tryVerify(() => find(line) !== null && find(line).visible)
            const button = find(line)
            waitForRendering(line)
            compare([button.text, button.compact, button.icon.name], ["Autre jour…", false, "view-calendar-day"])
            verify(button.mapToItem(root, button.width, 0).x <= root.width + 0.5, "within the screen")
            button.chosen()
            compare([shown, shell.undoShow], [1, null])
            verify(!button.visible, "asked once")
            shell.undoShow = { line: said, show: () => shown += 1 }
            compare([button.visible, button.text, button.compact], [true, "rules-show-it", true], "a rule's, as it was")
            mock.undoLine = "Autre chose."
            verify(!button.visible, "another change since")
            mock.undoLine = ""
            mock.status = ""
            shell.undoShow = null
        }

        // Review 40 R40-3: a file that does not read, refused by its writer, is said in the
        // window's words, never the English error, and « Set it aside » is offered beside it; any
        // other line keeps its own words and no such button.
        function test_a_refused_file_is_said_in_words_with_set_it_aside() {
            for (const phone of [false, true]) {
                const line = made(phone)
                const all = (item, out) => {
                    out = out || []
                    for (let i = 0; i < (item.children || []).length; ++i) {
                        out.push(item.children[i])
                        all(item.children[i], out)
                    }
                    return out
                }
                const button = () => all(line).filter(i => i.objectName === "lineSetAside")[0]
                mock.setAside = []
                // A file the sharing carries: its sentence, no button.
                mock.status = "/data/sioul/links.toml does not read (cut short): nothing was written"
                compare(mock.asked[mock.asked.length - 1], mock.status, "the answer asked of the backend, nothing read here")
                compare(line.sentence, "", "while it is composed: never the English error")
                tryCompare(line, "sentence", "file-unreadable-kept")
                wait(20)
                verify(!button() || !button().visible, "no « Set it aside » for a file that travels")
                mock.status = "/state/sioul/holder-questions.toml does not read (cut short): nothing was written"
                verify(!button() || !button().visible, "no button while it is composed")
                tryCompare(line, "sentence", "file-unreadable")
                tryVerify(() => button() && button().visible, 2000, "« Set it aside » beside it")
                compare(button().text, "file-set-aside-button")
                button().chosen()
                compare(mock.setAside, [mock.status])
                mock.status = "Saved."
                compare(line.sentence, "Saved.")
                verify(!button() || !button().visible, "no button for any other line")
                mock.status = ""
                line.destroy()
            }
        }

        // A phone's line at 412 points with a long « now » and the day's offer: the weather gives
        // way, nothing of the line ends past the screen's edge (the real profile's review of
        // 24 December 2026: the weather's icon ended at 426, its degrees at 454).
        function test_a_phone_s_line_keeps_within_the_screen() {
            const was = shell.moment
            shell.moment = Object.assign({}, was, { now: Object.assign({}, was.now, { short: "Travail jusqu'à 12:30, puis déjeuner avec l'équipe" }) })
            try {
                const line = made(true)
                wait(50)
                const out = []
                const walk = item => {
                    if (!item || item.visible === false)
                        return
                    if (item !== line && item.width > 0 && item.height > 0 && item.mapToItem(line, item.width, 0).x > line.width + 1)
                        out.push(String(item).split("(")[0] + " " + (item.objectName || item.text || "") + " ends at " + Math.round(item.mapToItem(line, item.width, 0).x))
                    for (const kid of item.children || [])
                        walk(kid)
                }
                walk(line)
                compare(out.join("; "), "", "nothing past 412 points")
                line.destroy()
            } finally {
                shell.moment = was
            }
        }

        function test_the_weather_s_pop_up_lies_inside_the_window() {
            for (const phone of [true, false]) {
                const line = made(phone)
                line.weatherApplet.openForecast()
                const popup = line.weatherApplet.popup
                inside(popup, line, phone, (phone ? "phone" : "computer") + ", the weather")
                // Taller than the room: it scrolls inside, never past the window.
                if (popup.contentItem.contentHeight > popup.contentItem.height + 0.5)
                    verify(popup.contentItem.interactive !== false, "it scrolls")
                popup.close()
                line.destroy()
            }
        }

        // A phone's keyboard, the pop-up already open (its field asks for it): the window's line
        // goes up over it, the pop-up with the line; a keyboard that covers the line too leaves
        // the pop-up above it all the same. Its field stays in sight.
        function test_the_choice_of_a_place_stays_above_the_keyboard() {
            mock.forecast = ""
            const line = made(true)
            const margins = root.Window.window.contentItem.SafeArea.additionalMargins
            try {
                line.weatherApplet.openForecast()
                const popup = line.weatherApplet.popup
                tryVerify(() => popup.opened)
                wait(50)
                const before = popup.y
                line.y = root.height - 330 - line.height
                tryVerify(() => popup.y + popup.height <= line.y + 0.5, 1000, "gone up with the line: " + (popup.y + popup.height) + " over " + line.y)
                verify(popup.y < before && popup.y >= 0)
                // The line left behind the keyboard.
                line.y = root.height - line.height
                margins.bottom = 330
                tryVerify(() => popup.y + popup.height <= root.height - 330 + 0.5, 1000, "above the keyboard: " + (popup.y + popup.height))
                verify(popup.y >= 0)
                const field = findChild(popup.contentItem, "weatherPlaceName")
                const at = field.mapToItem(root, 0, 0).y
                verify(at >= popup.y && at + field.height <= root.height - 330, "its field in sight, at " + at)
                popup.close()
            } finally {
                margins.bottom = 0
                line.destroy()
            }
        }

        // A phone's Back closes the pop-up first, the focus gone to the page behind or not: that
        // page never hears it.
        function test_back_closes_the_pop_up_before_the_page_behind() {
            const line = made(true)
            const page = createTemporaryQmlObject("import QtQuick; Item { property int backs: 0; Keys.onBackPressed: event => { backs += 1; event.accepted = true } }", root)
            for (const behind of [false, true]) {
                line.weatherApplet.openForecast()
                const popup = line.weatherApplet.popup
                tryVerify(() => popup.opened)
                if (behind)
                    page.forceActiveFocus()
                keyClick(Qt.Key_Back)
                tryVerify(() => !popup.visible, 1000, "closed, the focus " + (behind ? "on the page behind" : "its own"))
                compare(page.backs, 0, "the page stays")
            }
            page.forceActiveFocus()
            keyClick(Qt.Key_Back)
            compare(page.backs, 1, "then Back is the page's again")
            line.destroy()
        }

        function test_the_sounds_pop_up_lies_inside_the_window() {
            for (const phone of [true, false]) {
                const line = made(phone)
                line.openSounds()
                tryVerify(() => line.soundsApplet.menuOpen, 2000, "opened")
                const popup = line.soundsApplet.children.filter(c => c.item !== undefined && c.item !== null && c.item.opened !== undefined).map(c => c.item)[0]
                verify(popup !== undefined, "its pop-up")
                inside(popup, line, phone, (phone ? "phone" : "computer") + ", the sounds")
                popup.close()
                line.destroy()
            }
        }

        function test_the_card_now_lies_inside_the_window() {
            for (const phone of [true, false]) {
                const line = made(phone)
                line.nowDoor.openCard()
                const card = line.nowDoor.cardLoader.item
                inside(card, line, phone, (phone ? "phone" : "computer") + ", the card")
                card.close()
                line.destroy()
            }
        }

        // A wide window: the weather's pop-up under its button, moved in from the right edge.
        function test_on_a_wide_window_it_stays_by_its_button_inside_the_edges() {
            root.width = 1400
            root.height = 900
            shell.compact = false
            const line = createTemporaryObject(lineComponent, root, { width: 1400, atTop: true })
            line.height = line.implicitHeight
            waitForRendering(line)
            line.weatherApplet.openForecast()
            const popup = line.weatherApplet.popup
            tryVerify(() => popup.opened)
            wait(50)
            verify(popup.width < 600, "a pop-up, not a sheet: " + popup.width)
            verify(popup.x + popup.width <= root.width - testTheme.gap + 0.5, "inside the right edge")
            verify(Math.abs(popup.x + popup.width - (root.width - testTheme.gap)) < 1 || popup.x >= line.weatherApplet.mapToItem(root, 0, 0).x - 0.5, "by its button")
            popup.close()
        }

        // A file's text (qml-test.sh allows reading files), its comments left out.
        function code(url) {
            const request = new XMLHttpRequest()
            request.open("GET", url, false)
            request.send()
            return request.responseText.replace(/\/\*[\s\S]*?\*\//g, "").replace(/\/\/.*$/gm, "")
        }

        // 25 December 2026, on the phone: a sync refusal said above the line lay over « La
        // journée »'s field « Une ligne », which could not be reached while it showed. The bar
        // above a phone's line takes room of its own (`aboveRoom`), which the window gives it over
        // the line: the pages shrink by it, never covered. A computer's line, at the top, takes none.
        function test_the_bar_above_a_phone_s_line_takes_room_of_its_own() {
            const line = made(true)
            const find = (item, name) => {
                if (item.objectName === name)
                    return item
                for (const kid of item.children || []) {
                    const found = find(kid, name)
                    if (found)
                        return found
                }
                return null
            }
            const bar = find(line, "lineAbove")
            verify(bar !== null, "the bar above the line")
            compare(line.aboveRoom, 0, "nothing said: no room taken")
            mock.status = "home: the server refused the password."
            tryVerify(() => bar.visible, 2000, "said above the line")
            verify(bar.height > 0)
            compare(line.aboveRoom, bar.height, "its room, the bar's height")
            compare(bar.mapToItem(line, 0, 0).y, -bar.height, "right above the line, in that room")
            mock.status = ""
            tryCompare(line, "aboveRoom", 0)
            mock.undoLine = "Moved. Undo"
            compare(line.aboveRoom, bar.height, "Undo's ten seconds take the same room")
            mock.undoLine = ""
            compare(line.aboveRoom, 0)
            line.destroy()
            const top = made(false)
            mock.status = "home: the server refused the password."
            compare(top.aboveRoom, 0, "a computer's line says it in the title bar")
            mock.status = ""
            top.destroy()
            // The window gives that room: the bottom's room is the line's 44 points and the bar's,
            // the line loaded at its bottom, 44 high.
            const main = code(Qt.resolvedUrl("../../qml/main.qml"))
            verify(/Layout\.preferredHeight:\s*44 \+ \(bottomLine\.item \? \(bottomLine\.item as StatusLine\)\.aboveRoom : 0\)/.test(main), "main.qml's bottom room grows by aboveRoom")
            const loader = main.slice(main.indexOf("id: bottomLine"), main.indexOf("sourceComponent: StatusLine"))
            verify(loader.indexOf("anchors.bottom: parent.bottom") >= 0 && loader.indexOf("height: 44") >= 0 && loader.indexOf("anchors.fill") < 0, "the line at the room's bottom, 44 high: " + loader)
        }

        // A refusal that says what to type is read to its end above a phone's line: it wraps, and
        // the bar and its room grow with it; a short word keeps the bar's 40 points.
        function test_a_long_sentence_above_a_phone_s_line_wraps() {
            const line = made(true)
            const find = (item, name) => item.objectName === name ? item : Array.from(item.children || []).reduce((found, kid) => found || find(kid, name), null)
            const sentence = find(line, "lineAboveSentence")
            mock.status = "Saved."
            tryCompare(line, "aboveRoom", 40)
            for (const words of ["“3110202” is not a date: write 31102026 or 31/10/2026; for a whole month, 102026 or 10/2026.", "« 3110202 » n’est pas une date : écrivez 31102026 ou 31/10/2026 ; pour un mois entier, 102026 ou 10/2026."]) {
                mock.status = words
                tryVerify(() => sentence.text === words, 2000)
                tryVerify(() => sentence.lineCount > 1 && !sentence.truncated, 2000, "whole: " + sentence.lineCount + " lines")
                verify(line.aboveRoom >= sentence.contentHeight + 12, "its room: " + line.aboveRoom + " for " + sentence.contentHeight)
                verify(sentence.contentWidth <= sentence.width + 0.5)
            }
            mock.status = ""
            tryCompare(line, "aboveRoom", 0)
            line.destroy()
        }

        // The real profile's reviews (24 and 25 December 2026): in a computer's title bar, a notice
        // was cut to two words (« home : … »), the door, the day's offer, the sounds and the weather
        // taking the room. Said lately, the sentence gets its whole width or 360 points: the sounds
        // and the weather give way for its ten seconds, then come back; the door stays whole.
        function test_a_computer_s_notice_is_said_whole_for_its_ten_seconds() {
            const was = shell.moment
            shell.moment = Object.assign({}, was, { now: Object.assign({}, was.now, { short: "Travail jusqu'à 14:00, puis la sieste puis le goûter" }) })
            root.width = 820
            root.height = 600
            shell.compact = false
            const line = createTemporaryObject(lineComponent, root, { width: 820, atTop: true })
            line.height = line.implicitHeight
            waitForRendering(line)
            try {
                verify(line.weatherApplet.visible && line.soundsApplet.visible, "nothing said: the sounds and the weather")
                const sentence = "home: the server cannot be reached (connection refused by the host after three tries)."
                mock.status = sentence
                tryVerify(() => !line.weatherApplet.visible && !line.soundsApplet.visible, 2000, "they give way while it is said")
                const label = (function find(item) {
                    if (item.objectName === "lineSentence")
                        return item
                    for (const kid of item.children || []) {
                        const found = find(kid)
                        if (found)
                            return found
                    }
                    return null
                })(line)
                waitForRendering(line)
                verify(label.width >= Math.min(label.implicitWidth, line.sentenceLeast) - 1, "its room: " + label.width + " for " + label.implicitWidth)
                verify(line.nowDoor.width >= line.nowDoor.implicitWidth - 1, "the door whole")
                line.statusFresh = false
                tryVerify(() => line.weatherApplet.visible && line.soundsApplet.visible, 2000, "back after its ten seconds")
                // Room enough: nothing gives way.
                line.width = 1800
                mock.status = "Saved."
                wait(20)
                verify(line.weatherApplet.visible && line.soundsApplet.visible, "a short line in a wide bar: all stay")
            } finally {
                mock.status = ""
                shell.moment = was
            }
        }

        // Nothing said: the line of the day that can be closed keeps its room before the wind,
        // and leaves it where it would not fit anyway.
        function test_the_wind_leaves_its_room_to_the_day_to_close() {
            root.width = 1800
            root.height = 600
            shell.compact = false
            const was = shell.offer
            shell.offer = { kind: "day", line: "The work day is over: close it when you are ready.", button: "Close the day" }
            const line = createTemporaryObject(lineComponent, root, { width: 1800, atTop: true })
            line.height = line.implicitHeight
            const find = item => item.objectName === "offerLine" ? item : (item.children || []).reduce((found, kid) => found || find(kid), null)
            try {
                const offered = find(line)
                waitForRendering(line)
                verify(offered.visible && line.weatherApplet.windSaid, "a wide line: both")
                let alone = 0
                for (let width = 1780; width >= 700; width -= 40) {
                    line.width = width
                    waitForRendering(line)
                    const fits = offered.implicitWidth <= line.sentenceRoomBeside
                    tryCompare(offered, "visible", fits, 1000, "at " + width)
                    if (fits && !line.weatherApplet.windSaid)
                        alone++
                }
                verify(alone > 0, "some widths have room for the offer without the wind")
            } finally {
                shell.offer = was
            }
        }

        // The wind and good air take only the room left: a notice said lately takes it back from
        // them first, the weather itself staying; the line never runs past its width.
        function test_the_wind_gives_its_room_to_a_notice_before_the_weather_does() {
            root.width = 1100
            root.height = 600
            shell.compact = false
            const was = mock.forecast
            const line = createTemporaryObject(lineComponent, root, { width: 1100, atTop: true })
            line.height = line.implicitHeight
            try {
                verify(line.weatherApplet.windSaid && line.weatherApplet.airSaid, "nothing said: the wind and the air")
                mock.status = "home: the server cannot be reached (connection refused by the host after three tries)."
                tryVerify(() => !line.weatherApplet.windSaid, 2000, "the wind gives way")
                verify(line.weatherApplet.visible && line.weatherApplet.airSaid, "the weather and moderate air stay")
                line.statusFresh = false
                tryVerify(() => line.weatherApplet.windSaid, 2000, "back after")
                for (const width of [720, 800, 900, 1000]) {
                    line.width = width
                    waitForRendering(line)
                    verify(line.weatherApplet.mapToItem(line, line.weatherApplet.width, 0).x <= line.tooMuch.mapToItem(line, 0, 0).x, "at " + width)
                }
            } finally {
                mock.status = ""
                mock.forecast = was
            }
        }

        // A failure, then a success: a press on what the line says opens both, the newest first,
        // the sentence whole at their head, on a computer's title bar and on a phone; asked again
        // at each opening; with nothing said, a press on the empty title bar opens nothing.
        function test_a_press_on_the_sentence_opens_the_last_connections_data() {
            return [{ tag: "phone", phone: true, name: "lineAboveSentence" }, { tag: "computer", phone: false, name: "lineSentence" }]
        }
        function test_a_press_on_the_sentence_opens_the_last_connections(data) {
            const named = (item, name, into) => {
                if (item.objectName === name)
                    into.push(item)
                for (const kid of item.children || [])
                    named(kid, name, into)
                return into
            }
            const texts = item => (item.text !== undefined ? [item.text] : []).concat(...Array.from(item.children || []).map(texts))
            const line = made(data.phone)
            const popup = () => line.connections
            const label = named(line, data.name, [])[0]
            if (!data.phone) {
                mouseClick(label)
                wait(20)
                compare(line.connections, null, "nothing said, nothing opened")
            }
            const failure = { title: "Mail  ·  mail.example.org", error: "No answer in time.", carries: "Your sign-in.", line: "07:05  ·  home  ·  30 s" }
            const success = { title: "Mail  ·  mail.example.org", error: "", carries: "Your sign-in.", line: "07:06  ·  home  ·  1 s" }
            mock.connections = [failure]
            const sentence = "home: the server mail.example.org did not answer in time, and this sentence is far too long for its line, whichever line it is."
            mock.status = sentence
            tryVerify(() => label.visible && label.width > 40)
            waitForRendering(line)
            mouseClick(label, 20, label.height / 2)
            tryVerify(() => popup() !== null && popup().opened)
            const rows = () => named(popup().contentItem, "connectionRow", [])
            tryCompare(rows(), "length", 1)
            compare(named(popup().contentItem, "connectionsSentence", [])[0].text, sentence)
            verify(!named(popup().contentItem, "connectionsNone", [])[0].visible)
            popup().close()
            tryVerify(() => !popup().visible)
            mock.connections = [success, failure]
            mouseClick(label, 20, label.height / 2)
            tryVerify(() => popup().opened)
            mock.answered("connections ", JSON.stringify(mock.connections))
            tryVerify(() => rows().length === 2)
            compare(texts(rows()[0]).filter(t => t !== ""), [success.title, success.carries, success.line])
            compare(texts(rows()[1]).filter(t => t !== ""), [failure.title, failure.error, failure.carries, failure.line])
            const at = popup().contentItem.mapToItem(root, 0, 0)
            verify(at.x >= 0 && at.x + popup().width <= root.width + 0.5, "inside the window: " + at.x + ", " + popup().width)
            popup().close()
            mock.status = ""
            line.destroy()
        }

        // The real profile's review (24 December) and the phone (25 December): « … : le serveur
        // est injoignable » and « Google a refusé ce mot de passe » took a full row above the line
        // on every screen, said again at each sync. An account's sync problem gets no bar on a
        // phone (its card says it; a warm dot on the places' button and on Accounts); anything
        // else said and Undo still show. The backend says the line's kind with it, before it
        // (`set_status_background`), and the accounts' view comes a views making later (review
        // 45, R45-1: in that order the bar showed for one to four seconds and the page jumped).
        function test_an_account_s_sync_problem_gets_no_bar_on_a_phone() {
            const line = made(true)
            const refused = "home: Google refused this password ([AUTHENTICATIONFAILED] Invalid credentials)."
            const jumps = createTemporaryObject(spyComponent, root, { target: line, signalName: "aboveRoomChanged" })
            // The backend's order: the kind, then the line; the accounts' view not come yet.
            mock.accounts = "[]"
            mock.statusBackground = refused
            mock.status = refused
            wait(50)
            verify(line.backgroundSaid, "a background problem, known before the accounts' view")
            compare(line.aboveRoom, 0, "no bar for it")
            compare(jumps.count, 0, "the page never moved")
            // The accounts' view, a views making later: nothing moves.
            mock.accounts = JSON.stringify([{ id: "home", status: refused, status_error: true, enabled: true }])
            wait(20)
            compare(jumps.count, 0, "nor when the accounts come")
            // Another account's problem, other words: no bar either, from its first moment.
            const unreachable = "work: the server cannot be reached (timed out)."
            mock.statusBackground = unreachable
            mock.status = unreachable
            wait(20)
            compare(jumps.count, 0, "a new problem raises no bar")
            // Anything else said (a page writes the status itself): the bar shows, its room taken.
            mock.status = "Saved."
            tryCompare(line, "aboveRoom", 40, 2000, "anything else said shows")
            verify(!line.backgroundSaid, "the kind went with its line")
            // The background line said again: it is no bar of its own.
            mock.status = unreachable
            tryCompare(line, "aboveRoom", 0, 2000, "the background line again: no bar")
            // The person's own act answered in that line's very words (an act on the account meets
            // its watcher's problem: a flag refused, gone back): `set_status` clears the kind before
            // the line, which does not change. It is the person's answer: the bar shows, and a
            // computer says it whole again (review 47, R47-1; folded before, nothing said).
            line.statusFresh = false
            mock.statusBackground = ""
            mock.status = unreachable
            tryCompare(line, "aboveRoom", 40, 2000, "the person's answer in the background's words shows")
            verify(line.statusFresh, "a computer says it whole again")
            verify(!line.backgroundSaid, "no longer a background line")
            // The review's case: after a line of the person's, an answer in the background's words,
            // its kind cleared first as `set_status` does: shown, no jump.
            mock.status = "Saved."
            const before = jumps.count
            mock.statusBackground = ""
            mock.status = unreachable
            wait(50)
            compare(line.aboveRoom, 40, "after « Saved. », the answer in the background's words shows")
            compare(jumps.count, before, "the page never moved")
            // The background line said with its kind again: folded once more, at its next saying.
            mock.status = ""
            mock.statusBackground = unreachable
            mock.status = unreachable
            tryCompare(line, "aboveRoom", 0, 2000, "the background line, with its kind: no bar")
            // A step that clears the kind and then says another line decides once: no bar for the
            // line that goes, none left for an empty line.
            const steps = jumps.count
            mock.statusBackground = ""
            mock.status = ""
            wait(50)
            compare(line.aboveRoom, 0, "the line cleared: no bar")
            compare(jumps.count, steps, "the page never moved")
            mock.statusBackground = unreachable
            mock.status = unreachable
            wait(20)
            // Undo shows whatever the status says.
            mock.undoLine = "Moved. Undo"
            verify(line.aboveRoom > 0, "Undo shows")
            mock.undoLine = ""
            // A backend without the kind (an older stand-in): the line shows, as any other.
            mock.statusBackground = ""
            mock.status = ""
            mock.status = refused
            tryVerify(() => line.aboveRoom > 0, 2000, "no kind said: shown")
            mock.status = ""
            mock.accounts = "[]"
            line.destroy()
        }

        // 15dg (28 December 2026): « … le serveur est injoignable » stayed in the title bar after
        // the account synced fine. A sync that goes through takes its own background line away,
        // the kind and then the line in one step (backend.rs `problem_over`): a phone raises no bar
        // for it, the page never moves, and the line says nothing any more, on a computer too.
        function test_a_problem_gone_leaves_no_bar_and_no_line() {
            for (const phone of [true, false]) {
                const line = made(phone)
                const unreachable = "home: the server cannot be reached (timed out)."
                const jumps = createTemporaryObject(spyComponent, root, { target: line, signalName: "aboveRoomChanged" })
                mock.statusBackground = unreachable
                mock.status = unreachable
                wait(50)
                verify(line.backgroundSaid, (phone ? "phone" : "computer") + ": the problem said in the background")
                compare(line.sentence, unreachable)
                // The account synced again: the kind, then the line, in the same step.
                mock.statusBackground = ""
                mock.status = ""
                wait(50)
                compare(line.sentence, "", (phone ? "phone" : "computer") + ": the line says nothing of it")
                verify(!line.backgroundSaid)
                compare(line.aboveRoom, 0, "no bar for the change")
                verify(!line.statusAbove && !line.statusFresh, "nothing fresh to say")
                if (phone)
                    compare(jumps.count, 0, "the page never moved")
                line.destroy()
            }
        }

        // Review 45, R45-2: the warm dot counts what the person can act on, on accounts switched
        // on: a password wanted, a sign-in refused, a problem that lasts (a certificate, no
        // server). An account switched off with an old refusal, an offline spell (a network
        // error, its line still on the card) and a server's wait light nothing. Each account
        // needing the person is named once, for a screen reader (R45-9).
        function test_the_warm_dot_counts_what_you_can_act_on() {
            const trouble = createTemporaryObject(troubleComponent, root)
            const accounts = list => JSON.stringify(list)
            const refused = "gmail: Google refused this password."
            compare(trouble.any, false, "nothing said")
            trouble.accounts = accounts([{ id: "gmail", identity: "noa@gmail.example", enabled: false, status: refused, status_error: true, status_lasting: true, password_wanted: true, sign_in_refused: true }])
            compare(trouble.any, false, "switched off: no dot")
            trouble.accounts = accounts([{ id: "home", identity: "noa@example.org", enabled: true, status: "home: the server cannot be reached (timed out).", status_error: true, status_lasting: false, password_wanted: false, sign_in_refused: false }])
            compare(trouble.any, false, "offline: no dot, its line on the card")
            trouble.accounts = accounts([{ id: "home", identity: "noa@example.org", enabled: true, status: "home: the server asks to wait until 14:20.", status_error: false, status_lasting: false }])
            compare(trouble.any, false, "a server's wait: no dot")
            trouble.accounts = accounts([{ id: "gmail", identity: "noa@gmail.example", enabled: true, status: refused, status_error: true, status_lasting: true, password_wanted: true, sign_in_refused: true },
                                         { id: "gmail-dav", identity: "noa@gmail.example", enabled: true, status: "", status_error: false, sign_in_refused: true },
                                         { id: "work", identity: "noa@work.example", enabled: true, status: "work: the certificate could not be checked.", status_error: true, status_lasting: true },
                                         { id: "home", identity: "noa@example.org", enabled: true, status: "home: the server cannot be reached.", status_error: true, status_lasting: false }])
            compare(trouble.any, true, "a refusal, a certificate: the dot")
            compare(trouble.names, ["noa@gmail.example", "noa@work.example"], "each named once, never the offline one")
            trouble.accounts = accounts([{ id: "phone", enabled: true, status: "", status_error: false, password_wanted: true }])
            compare(trouble.names, ["phone"], "no password here yet: the dot, named by its id")
            trouble.accounts = "not JSON"
            compare(trouble.any, false, "an unreadable view: none")
            // The window's dots and their words: on the places' button (a phone's) and on Accounts.
            const main = code(Qt.resolvedUrl("../../qml/main.qml"))
            verify(/readonly property bool accountTrouble: accountTroubleOf\.any/.test(main), "main.qml's accountTrouble is AccountTrouble's")
            verify(/AccountTrouble \{\s*id: accountTroubleOf\s*accounts: sioul\.accounts\s*\}/.test(main), "fed with the accounts' view")
            verify(/accountTroubleSaid: accountTroubleOf\.any \? sioul\.textWith\("accounts-need-you", "names", accountTroubleOf\.names\.join\(", "\)\) : ""/.test(main), "the accounts named")
            verify(/Accessible\.description: window\.accountTroubleSaid\s*onClicked: window\.placesOpen = true/.test(main), "the places' button says them")
            verify(/objectName: "menuTroubleDot"\s*visible: window\.accountTrouble/.test(main), "the places' button's dot")
            const places = code(Qt.resolvedUrl("../../qml/Places.qml"))
            verify(/objectName: "accountsDot"\s*visible: sioulButton\.modelData\.page === 11 && column\.window\.accountTrouble === true/.test(places), "Accounts' dot")
            verify(/Accessible\.description: \[sioulButton\.modelData\.page === 11 \? \(column\.window\.accountTroubleSaid \|\| ""\) : "", sioulButton\.keys\]/.test(places), "Accounts says them before its keys")
        }
    }
}

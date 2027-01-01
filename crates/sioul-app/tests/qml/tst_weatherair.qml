// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The air and the wind beside the weather (WeatherApplet.qml;
// docs/weather.md), on a stand-in for Sioul, both in words: in the status
// line, what its room allows, the air from moderate on first, then the wind
// with an arrow that shows where it goes, its gusts, then good or fair air;
// in the pop-up, under each hour and part of a day; the chance of rain
// behind a raindrop that names it; the line for effort outdoors only when
// something is high; what sets the air's level and its scale; no switch (it
// is Settings ▸ Display's); off, none of it. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1000
    // Tall enough for the whole pop-up: shorter, it scrolls inside (LinePopup.qml, tst_linepopups.qml).
    height: 1000

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property string forecast: ""
        property string placesFound: ""
        function text(key) { return key }
        function textWith(key, name, value) { return key + ": " + value }
        function findPlaces(name) {}
        function setWeatherPlace(name, latitude, longitude) {}
    }

    readonly property string credit: "Air quality by Open-Meteo.com, generated using Copernicus Atmosphere Monitoring Service information 2026"
    // The air over the hour under way and the next four, and the line for effort over the rows, as weather.rs writes them.
    readonly property var moderate: ({ band: "moderate", index: 45, short: "Air: moderate", effort: "Outdoor effort: moderate air from 12:00.", matters: true, mostly: "Mostly fine particles (PM2.5).", main: "pm2_5", leads: "What sets the air's level in the next hours: fine particles (PM2.5).", credit: root.credit })
    readonly property var pollen: ({ band: "fair", index: 30, short: "Air: fair", effort: "Outdoor effort: high grass pollen this evening.", matters: false, mostly: "Mostly ozone (O₃).", main: "ozone", credit: root.credit })
    readonly property var fine: ({ band: "fair", index: 30, short: "Air: fair", effort: "", matters: false, mostly: "Mostly ozone (O₃).", main: "ozone", credit: root.credit })

    readonly property var names: ({ "good": "Air: good", "fair": "Air: fair", "moderate": "Air: moderate", "poor": "Air: poor", "very-poor": "Air: very poor", "extremely-poor": "Air: extremely poor" })

    readonly property var west: ({ text: "22 km/h, from the west", gusts: "", said: "Wind: 22 km/h, from the west", to: 90, calm: false })
    readonly property var stormy: ({ text: "38 km/h, from the southwest", gusts: "gusts 60 km/h", said: "Wind: 38 km/h, from the southwest, gusts 60 km/h", to: 45, calm: false })
    readonly property var calm: ({ text: "Calm wind", gusts: "", said: "Calm wind", to: null, calm: true })

    // `shown`'s JSON with these winds, now's first; an hour without one says none.
    function windy(json, winds) {
        const all = JSON.parse(json)
        const rows = [all.view.now].concat(all.view.hours, all.view.parts)
        winds.forEach((wind, i) => { if (wind) rows[i].wind = wind })
        return JSON.stringify(all)
    }

    function slot(label, band, rain) {
        return { label: label, icon: "weather-clouds-symbolic", temperature: "6°", rain: rain ? rain + " %" : "", rain_said: rain ? "Chance of rain: " + rain + " %" : "", words: "Overcast", air: band ? root.names[band] : "", air_band: band }
    }

    // The JSON backend.rs gives (`update_weather`): the place, the view, the credit, whether the air is asked for.
    function shown(air, airOn, bands) {
        return JSON.stringify({
            place: "Geneva, Geneva, Switzerland",
            credit: "Weather data by Open-Meteo.com",
            air_on: airOn,
            view: {
                now: root.slot("Now", bands[0], 0),
                hours: [root.slot("11:00", bands[1], 40), root.slot("12:00", bands[2], 0), root.slot("13:00", bands[3], 0), root.slot("14:00", bands[4], 0)],
                parts: [root.slot("This evening", bands[5], 0)],
                air: air
            }
        })
    }

    Component {
        id: appletComponent

        WeatherApplet {
            sioul: mock
            theme: testTheme
        }
    }

    TestCase {
        name: "WeatherAir"
        when: windowShown

        function all(item, test, into) {
            const found = into || []
            if (!item)
                return found
            if (test(item))
                found.push(item)
            for (let i = 0; i < (item.children || []).length; ++i)
                all(item.children[i], test, found)
            return found
        }

        function named(item, name) {
            return all(item, i => i.objectName === name)[0]
        }

        function made(json, compact, below) {
            mock.forecast = json
            const applet = createTemporaryObject(appletComponent, root, { compact: compact, below: below !== false })
            verify(applet !== null)
            waitForRendering(applet)
            return applet
        }

        function opened(applet) {
            applet.openForecast()
            tryVerify(() => applet.popup !== null && applet.popup.opened)
            waitForRendering(applet.popup.contentItem)
            return applet.popup.contentItem
        }

        // The credits' links in the muted colour of their text: Qt gives `linkColor` to a
        // StyledText alone, and the system's own blue, which reads badly on one theme or the
        // other, to a RichText.
        function test_the_credits_links_take_the_theme_s_colour() {
            const applet = made(root.shown(root.moderate, true, ["fair", "fair", "moderate", "moderate", "good", "moderate"]), false)
            const inside = opened(applet)
            for (const name of ["weatherCredit", "airCredit"]) {
                const credit = named(inside, name)
                verify(credit.visible && credit.text.indexOf("<a href=") === 0, name)
                compare(credit.textFormat, Text.StyledText, name)
                compare(String(credit.linkColor), String(testTheme.muted), name)
                // As drawn: no pixel of it bluer than the muted colour allows.
                const image = grabImage(credit)
                let blue = 0
                for (let x = 0; x < image.width; ++x)
                    for (let y = 0; y < image.height; ++y)
                        blue = Math.max(blue, image.blue(x, y) - image.red(x, y))
                verify(blue <= 255 * Math.max(0, testTheme.muted.b - testTheme.muted.r) + 60, name + " drawn in blue: " + blue)
            }
        }

        // A place chosen, its field lets the focus go: opened next, the forecast raises no keyboard.
        function test_a_place_chosen_leaves_no_field_waiting() {
            const applet = made(root.shown(root.moderate, true, ["fair", "fair", "moderate", "moderate", "good", "moderate"]), false)
            opened(applet)
            applet.choosing = true
            const field = named(applet.popup.contentItem, "weatherPlaceName")
            tryVerify(() => field.visible)
            field.forceActiveFocus()
            verify(field.activeFocus)
            mock.placesFound = JSON.stringify([{ name: "Geneva", latitude: 1, longitude: 2 }])
            try {
                let found = null
                tryVerify(() => (found = all(applet.popup.contentItem, i => i.modelData !== undefined && i.text === "Geneva")[0]) !== undefined)
                found.clicked()
                tryVerify(() => !applet.popup.visible)
                opened(applet)
                verify(!applet.choosing && !field.focus && !field.activeFocus, "the forecast alone")
            } finally {
                mock.placesFound = ""
            }
        }

        function test_the_line_says_the_air_from_moderate_on() {
            const applet = made(root.shown(root.moderate, true, ["fair", "fair", "moderate", "moderate", "good", "moderate"]), false)
            const short = named(applet, "airShort")
            verify(short.visible)
            compare(short.text, "Air: moderate")
            // The line for effort in the tip and in the name screen readers say.
            verify(applet.tip.indexOf(root.moderate.effort) >= 0, applet.tip)
            verify(applet.name.indexOf(root.moderate.effort) >= 0, applet.name)
        }

        // The room given, the least needed goes first: good air, the gusts, the wind; the air from
        // moderate on stays. Never an arrow without its words, nor past the room.
        function test_what_shows_in_the_line_follows_its_room() {
            const fair = ["fair", "fair", "good", "good", "good", "fair"]
            const parts = (applet) => ["airShort", "windWords", "windGusts", "windArrow"].map(n => named(applet, n).visible)
            let applet = made(root.windy(root.shown(root.fine, true, fair), [root.stormy]), false)
            compare(parts(applet).join(), "true,true,true,true")
            compare(named(applet, "windWords").text + named(applet, "windGusts").text, "38 km/h, from the southwest, gusts 60 km/h")
            compare(named(applet, "windArrow").rotation, 45, "it goes to the northeast")
            const seen = []
            for (let room = 500; room >= 40; room -= 1) {
                applet.room = room
                const now = parts(applet).join()
                if (seen[seen.length - 1] !== now)
                    seen.push(now)
                // The layout follows at its next pass.
                tryVerify(() => applet.implicitWidth <= Math.max(room, applet.leastWidth) + 1.5, 1000, room + ": " + applet.implicitWidth)
            }
            // Without the wind's place, good air has some of its own until that is gone too.
            compare(seen.join(" "), "true,true,true,true false,true,true,true true,true,false,true false,true,false,true true,false,false,false false,false,false,false")
            applet = made(root.windy(root.shown(root.moderate, true, fair), [root.stormy]), false)
            applet.room = 40
            compare(parts(applet).join(), "true,false,false,false", "moderate air whatever the room")
            verify(Qt.colorEqual(named(applet, "airShort").color, testTheme.warm))
        }

        // A phone's line: the air from moderate on beside the temperature, or under it, cut short
        // rather than left out; good air only where it fits.
        function test_a_phone_s_line_says_moderate_air_under_the_temperature() {
            const applet = made(root.shown(root.moderate, true, ["moderate", "moderate", "fair", "fair", "good", "moderate"]), true, false)
            verify(named(applet, "airShort").visible && !named(applet, "airUnder").visible)
            applet.room = 90
            verify(!named(applet, "airShort").visible && named(applet, "airUnder").visible)
            compare(named(applet, "airUnder").text, "Air: moderate")
            tryVerify(() => applet.implicitWidth <= 91)
            verify(applet.implicitHeight <= 44)
            // The worse air ahead whole or not at all, never without its hour.
            const ahead = made(root.shown(Object.assign({}, root.moderate, { short: "Air: moderate from 12:00" }), true, ["good", "good", "moderate", "fair", "good", "moderate"]), true, false)
            const under = named(ahead, "airUnder")
            for (let room = 300; room >= 40; room -= 5) {
                ahead.room = room
                tryVerify(() => !under.visible || !under.truncated, 1000, "at " + room)
            }
            verify(!under.visible && ahead.tip.indexOf("Air: moderate from 12:00") >= 0)
            // Bad now and worse ahead: now's own where the whole sentence does not fit, in its colour.
            const bad = made(root.shown(Object.assign({}, root.moderate, { band: "poor", short: "Air: poor from 13:00" }), true, ["moderate", "moderate", "moderate", "poor", "good", "moderate"]), true, false)
            const own = named(bad, "airUnder")
            bad.room = Math.ceil(bad.wholeUnder)
            verify(own.visible)
            compare(own.text, "Air: poor from 13:00")
            bad.room = Math.ceil(bad.wholeUnder) - 1
            verify(own.visible)
            compare(own.text, "Air: moderate")
            verify(Qt.colorEqual(own.color, testTheme.warm))
            bad.room = 90
            verify(own.visible && !named(bad, "airShort").visible)
            compare(own.text, "Air: moderate")
            const good = made(root.shown(root.fine, true, ["fair", "fair", "good", "good", "good", "fair"]), true, false)
            good.room = 90
            verify(!named(good, "airShort").visible && !named(good, "airUnder").visible)
        }

        // A computer's narrow window, its line at the top: moderate air whatever the room.
        function test_a_narrow_computer_s_line_keeps_moderate_air() {
            const applet = made(root.shown(root.moderate, true, ["moderate", "moderate", "fair", "fair", "good", "moderate"]), true, true)
            applet.room = 40
            verify(named(applet, "airShort").visible && !named(applet, "airUnder").visible)
            verify(applet.leastWidth >= applet.bareWidth + applet.airWidth)
        }

        // A forecast some hours old says when it was fetched, in the pop-up, the tip and the
        // name; past a day its wind leaves the line, not the rows.
        function test_an_old_forecast_says_its_age() {
            const aged = (fetched, old) => {
                const all = JSON.parse(root.windy(root.shown(root.fine, true, ["fair", "fair", "good", "good", "good", "fair"]), [root.west]))
                all.view.fetched = fetched
                all.view.aged = old
                return JSON.stringify(all)
            }
            const few = made(aged("Forecast fetched on Mon 14 Dec 06:12.", false), false)
            verify(named(few, "windWords").visible)
            const fresh = made(aged("", false), false)
            verify(!named(opened(fresh), "weatherFetched").visible)
            fresh.popup.close()
            const old = made(aged("Forecast fetched on Mon 14 Dec 06:12.", true), false)
            verify(!named(old, "windWords").visible && !named(old, "windArrow").visible)
            compare(old.Accessible.name, "Now: Overcast, 6°. Air: fair. Forecast fetched on Mon 14 Dec 06:12.")
            const content = opened(old)
            verify(named(content, "weatherFetched").visible)
            compare(all(content, i => i.objectName === "rowWind")[0].text, root.west.text, "the rows keep it")
        }

        // Screen readers hear both whole, whatever the line has room for.
        function test_the_name_says_the_wind_and_the_air() {
            const applet = made(root.windy(root.shown(root.fine, true, ["fair", "fair", "good", "good", "good", "fair"]), [root.stormy]), false)
            applet.room = 40
            compare(applet.Accessible.name, "Now: Overcast, 6°. Wind: 38 km/h, from the southwest, gusts 60 km/h. Air: fair")
            verify(applet.tip.indexOf(root.stormy.said) >= 0 && applet.tip.indexOf("Air: fair") >= 0, applet.tip)
        }

        // Calm: nothing in the line, a word and no arrow in the pop-up. No wind known (a forecast
        // an older Sioul kept): nothing at all.
        function test_a_calm_wind_has_no_arrow_and_an_unknown_one_no_word() {
            const applet = made(root.windy(root.shown(root.fine, true, ["fair", "fair", "good", "good", "good", "fair"]), [root.calm, root.west, null, root.stormy]), false)
            verify(!named(applet, "windWords").visible && !named(applet, "windArrow").visible)
            const content = opened(applet)
            const words = all(content, i => i.objectName === "rowWind")
            compare(words.map(w => w.text).join("|"), "Calm wind|22 km/h, from the west||38 km/h, from the southwest, gusts 60 km/h||")
            compare(words[3].Accessible.name, root.stormy.said)
            const arrows = all(content, i => i.objectName === "rowArrow")
            compare(arrows.map(a => a.visible).join(), "false,true,false,true,false,false")
            compare([arrows[1].rotation, arrows[3].rotation].join(), "90,45")
        }

        // Each row says its air in words, coloured from moderate on; no switch on the card.
        function test_a_word_per_row() {
            const bands = ["good", "fair", "moderate", "poor", "very-poor", "extremely-poor"]
            const applet = made(root.shown(root.moderate, true, bands), false)
            const content = opened(applet)
            const said = all(content, i => i.objectName === "rowAir")
            compare(said.length, 6, "now, four hours, one part of a day")
            verify(said.every(l => l.visible))
            compare(said.map(l => l.text).join(","), "Air: good,Air: fair,Air: moderate,Air: poor,Air: very poor,Air: extremely poor")
            const colours = [testTheme.muted, testTheme.muted, testTheme.warm, testTheme.forged, testTheme.forged, testTheme.forged]
            verify(said.every((l, i) => Qt.colorEqual(l.color, colours[i])))
            // What sets it, and what the scale is.
            compare(named(content, "airLeads").text, root.moderate.leads)
            verify(named(content, "airScale").visible)
            compare(named(content, "airScale").text, "air-scale")
            compare(all(content, i => i instanceof AbstractButton && i.checkable).length, 0, "the switch lives in Settings")
        }

        // The chance of rain behind a raindrop that names it; none where rain is unlikely.
        function test_the_rain_has_its_icon() {
            const applet = made(root.shown(root.fine, true, ["fair", "fair", "fair", "fair", "good", "fair"]), false)
            const content = opened(applet)
            const drops = all(content, i => i.objectName === "rainIcon")
            compare(drops.length, 6)
            const shown = drops.filter(d => d.visible)
            compare(shown.length, 1, "only 11:00 has a chance worth saying")
            compare(shown[0].iconName, "raindrop-symbolic")
            compare(shown[0].Accessible.name, "Chance of rain: 40 %")
        }

        function test_no_effort_line_when_the_air_is_fine() {
            const applet = made(root.shown(root.fine, true, ["fair", "fair", "good", "good", "good", "fair"]), false)
            compare(applet.effort, "")
            const content = opened(applet)
            verify(!named(content, "effortLine").visible)
            verify(applet.tip.indexOf("Outdoor effort") < 0, applet.tip)
        }

        function test_the_effort_line_when_pollen_is_high() {
            const applet = made(root.shown(root.pollen, true, ["fair", "fair", "good", "good", "good", "fair"]), false)
            compare(named(applet, "airShort").text, "Air: fair")
            const content = opened(applet)
            const line = named(content, "effortLine")
            verify(line.visible)
            compare(line.text, "Outdoor effort: high grass pollen this evening.")
        }

        function test_off_none_of_it() {
            const applet = made(root.shown(null, false, ["", "", "", "", "", ""]), false)
            verify(!named(applet, "airShort").visible)
            const content = opened(applet)
            verify(["rowAir", "airLeads", "airScale"].every(n => all(content, i => i.objectName === n).every(l => !l.visible)))
            verify(!named(content, "effortLine").visible)
        }

        // A forecast an older Sioul kept (no band, no effort): no word, no line, nothing broken.
        function test_an_older_forecast() {
            const applet = made(root.shown({ band: "fair", index: 30, short: "Air: fair", matters: false, credit: root.credit }, true, ["", "", "", "", "", ""]), false)
            const content = opened(applet)
            verify(all(content, i => i.objectName === "rowAir").every(l => !l.visible))
            verify(!named(content, "effortLine").visible)
        }
    }
}

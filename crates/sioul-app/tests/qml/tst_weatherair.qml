// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The air beside the weather (WeatherApplet.qml; docs/weather.md), on a
// stand-in for Sioul: in the status line, its two words only while the hours
// to come ask for an easy ride, never on a narrow window; in the pop-up, its
// word beside each hour and part of a day, its line, what sets it, its
// credit, and the switch that hides it, whose press writes the setting; off,
// none of it; on with no forecast of the air yet, a line that says so. Run by
// tools/qml-test.sh.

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
        property var airSet: []
        function text(key) { return key }
        function textWith(key, name, value) { return key + ": " + value }
        function setWeatherAir(on) { mock.airSet = mock.airSet.concat([on]) }
        function findPlaces(name) {}
        function setWeatherPlace(name, latitude, longitude) {}
    }

    // The air over the hour under way and the next four, as weather.rs writes it.
    readonly property var moderate: ({ band: "moderate", index: 45, advice: "easy", short: "Moderate air", line: "Moderate air until 12:00: ride easy, on short trips.", matters: true, mostly: "Mostly fine particles (PM2.5).", main: "pm2_5", credit: "Air quality by Open-Meteo.com, generated using Copernicus Atmosphere Monitoring Service information 2026" })
    readonly property var fair: ({ band: "fair", index: 30, advice: "as-usual", short: "Fair air", line: "Fair air: ride as usual.", matters: false, mostly: "Mostly ozone (O₃).", main: "ozone", credit: "Air quality by Open-Meteo.com, generated using Copernicus Atmosphere Monitoring Service information 2026" })

    function slot(label, air) {
        return { label: label, icon: "weather-clouds-symbolic", temperature: "6°", rain: "", words: "Overcast", air: air }
    }

    // The JSON backend.rs gives (`update_weather`): the place, the view, the credit, whether the air is asked for.
    function shown(air, airOn, words) {
        return JSON.stringify({
            place: "Geneva, Geneva, Switzerland",
            credit: "Weather data by Open-Meteo.com",
            air_on: airOn,
            view: {
                now: root.slot("Now", words[0]),
                hours: [root.slot("11:00", words[1]), root.slot("12:00", words[2]), root.slot("13:00", words[3]), root.slot("14:00", words[4])],
                parts: [root.slot("This evening", words[5])],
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

        function made(json, compact) {
            mock.forecast = json
            mock.airSet = []
            const applet = createTemporaryObject(appletComponent, root, { compact: compact, below: true })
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

        function test_the_line_says_the_air_when_it_asks_for_an_easy_ride() {
            const applet = made(root.shown(root.moderate, true, ["moderate", "moderate", "fair", "fair", "good", "moderate"]), false)
            const short = named(applet, "airShort")
            verify(short.visible)
            compare(short.text, "Moderate air")
            // Its line in the tip and in the name screen readers say.
            verify(applet.tip.indexOf(root.moderate.line) >= 0, applet.tip)
            verify(applet.name.indexOf(root.moderate.line) >= 0, applet.name)
        }

        function test_good_or_fair_air_stays_out_of_the_line() {
            const applet = made(root.shown(root.fair, true, ["fair", "fair", "good", "good", "good", "fair"]), false)
            verify(!named(applet, "airShort").visible)
            // Said in the pop-up all the same.
            const content = opened(applet)
            compare(named(content, "airLine").text, "Fair air: ride as usual.")
            verify(named(content, "airLine").visible)
            verify(!named(content, "airMostly").visible, "what sets the index is said only when it matters")
        }

        function test_a_narrow_window_keeps_its_room() {
            const applet = made(root.shown(root.moderate, true, ["moderate", "moderate", "fair", "fair", "good", "moderate"]), true)
            verify(!named(applet, "airShort").visible)
        }

        function test_the_pop_up_says_the_air_hour_by_hour() {
            const applet = made(root.shown(root.moderate, true, ["moderate", "moderate", "fair", "fair", "good", "moderate"]), false)
            const content = opened(applet)
            const words = all(content, i => i.objectName === "airWord")
            compare(words.length, 6, "now, four hours, one part of a day")
            compare(words.map(w => w.text).join(","), "moderate,moderate,fair,fair,good,moderate")
            verify(words.every(w => w.visible))
            compare(named(content, "airLine").text, root.moderate.line)
            compare(named(content, "airMostly").text, "Mostly fine particles (PM2.5).")
            verify(named(content, "airMostly").visible)
            verify(!named(content, "airNone").visible)
            // The switch, on: a press turns the air off, as written in the settings.
            const box = named(content, "airSwitch")
            verify(box.checked)
            mouseClick(box)
            compare(mock.airSet.length, 1)
            compare(mock.airSet[0], false)
            // Back to what the setting says until the window hears it changed.
            verify(box.checked)
            mock.forecast = root.shown(null, false, ["", "", "", "", "", ""])
            tryVerify(() => !box.checked)
        }

        function test_off_none_of_it() {
            const applet = made(root.shown(null, false, ["", "", "", "", "", ""]), false)
            verify(!named(applet, "airShort").visible)
            const content = opened(applet)
            verify(all(content, i => i.objectName === "airWord").every(w => !w.visible))
            verify(!named(content, "airLine").visible)
            verify(!named(content, "airNone").visible, "off: nothing to wait for")
            const box = named(content, "airSwitch")
            verify(!box.checked)
            mouseClick(box)
            compare(mock.airSet[0], true)
        }

        function test_on_with_no_forecast_of_the_air_yet() {
            const applet = made(root.shown(null, true, ["", "", "", "", "", ""]), false)
            const content = opened(applet)
            verify(named(content, "airNone").visible)
            compare(named(content, "airNone").text, "air-none")
            verify(!named(content, "airLine").visible)
            verify(named(content, "airSwitch").checked)
        }
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The air beside the weather (WeatherApplet.qml, AirLevel.qml;
// docs/weather.md), on a stand-in for Sioul: in the status line, its two
// words only from moderate on, never on a narrow window; in the pop-up, its
// level as an icon beside each hour and part of a day, named for screen
// readers and on hover; the chance of rain behind a raindrop that names it;
// the line for effort outdoors only when something is high; no switch (it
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
    readonly property var moderate: ({ band: "moderate", index: 45, short: "Moderate air", effort: "Outdoor effort: moderate air from 12:00.", matters: true, mostly: "Mostly fine particles (PM2.5).", main: "pm2_5", credit: root.credit })
    readonly property var pollen: ({ band: "fair", index: 30, short: "Fair air", effort: "Outdoor effort: high grass pollen this evening.", matters: false, mostly: "Mostly ozone (O₃).", main: "ozone", credit: root.credit })
    readonly property var fine: ({ band: "fair", index: 30, short: "Fair air", effort: "", matters: false, mostly: "Mostly ozone (O₃).", main: "ozone", credit: root.credit })

    readonly property var names: ({ "good": "Good air", "fair": "Fair air", "moderate": "Moderate air", "poor": "Poor air", "very-poor": "Very poor air", "extremely-poor": "Extremely poor air" })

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

        function made(json, compact) {
            mock.forecast = json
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

        function test_the_line_says_the_air_from_moderate_on() {
            const applet = made(root.shown(root.moderate, true, ["fair", "fair", "moderate", "moderate", "good", "moderate"]), false)
            const short = named(applet, "airShort")
            verify(short.visible)
            compare(short.text, "Moderate air")
            // The line for effort in the tip and in the name screen readers say.
            verify(applet.tip.indexOf(root.moderate.effort) >= 0, applet.tip)
            verify(applet.name.indexOf(root.moderate.effort) >= 0, applet.name)
        }

        function test_a_narrow_window_keeps_its_room() {
            const applet = made(root.shown(root.moderate, true, ["moderate", "moderate", "fair", "fair", "good", "moderate"]), true)
            verify(!named(applet, "airShort").visible)
        }

        // Each row: its level as an icon, named by its band, and no word beside it; no switch on the card.
        function test_an_icon_per_row_named_by_its_band() {
            const bands = ["good", "fair", "moderate", "poor", "very-poor", "extremely-poor"]
            const applet = made(root.shown(root.moderate, true, bands), false)
            const content = opened(applet)
            const levels = all(content, i => i.objectName === "airLevel")
            compare(levels.length, 6, "now, four hours, one part of a day")
            verify(levels.every(l => l.visible))
            compare(levels.map(l => l.band).join(","), bands.join(","))
            compare(levels.map(l => l.Accessible.name).join(","), "Good air,Fair air,Moderate air,Poor air,Very poor air,Extremely poor air")
            compare(levels.map(l => l.ToolTip.text).join(","), "Good air,Fair air,Moderate air,Poor air,Very poor air,Extremely poor air")
            // One dot for good air, six for extremely poor: the look tells the level.
            compare(levels.map(l => l.dots).join(","), "1,2,3,4,5,6")
            // No word for the air in the rows, no switch, no explanation on the card.
            compare(all(content, i => i.visible && (i.text === "moderate" || i.text === "Moderate air")).length, 0)
            compare(all(content, i => i instanceof AbstractButton && i.checkable).length, 0, "the switch lives in Settings")
            compare(all(content, i => i.text === "air-privacy" || i.text === "air-show").length, 0)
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
            verify(!named(applet, "airShort").visible)
            compare(applet.effort, "")
            const content = opened(applet)
            verify(!named(content, "effortLine").visible)
            verify(applet.tip.indexOf("Outdoor effort") < 0, applet.tip)
        }

        function test_the_effort_line_when_pollen_is_high() {
            const applet = made(root.shown(root.pollen, true, ["fair", "fair", "good", "good", "good", "fair"]), false)
            // Fair air: the status line keeps quiet; the pop-up says the pollen.
            verify(!named(applet, "airShort").visible)
            const content = opened(applet)
            const line = named(content, "effortLine")
            verify(line.visible)
            compare(line.text, "Outdoor effort: high grass pollen this evening.")
        }

        function test_off_none_of_it() {
            const applet = made(root.shown(null, false, ["", "", "", "", "", ""]), false)
            verify(!named(applet, "airShort").visible)
            const content = opened(applet)
            verify(all(content, i => i.objectName === "airLevel").every(l => !l.visible))
            verify(!named(content, "effortLine").visible)
        }

        // A forecast an older Sioul kept (no band, no effort): no level, no line, nothing broken.
        function test_an_older_forecast() {
            const applet = made(root.shown({ band: "fair", index: 30, short: "Fair air", matters: false, credit: root.credit }, true, ["", "", "", "", "", ""]), false)
            const content = opened(applet)
            verify(all(content, i => i.objectName === "airLevel").every(l => !l.visible))
            verify(!named(content, "effortLine").visible)
        }
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The weather in the status line, in one colour, a button of the line
// (LineButton.qml): now alone, as an icon and a temperature, on every width
// (the redesign of « now », choice 10: the bar keeps what now is for in
// sight); a tip says what it is. On a click, the next four
// hours, then the parts of the days to come, and where the data comes from.
// Without a place, a quiet icon that offers to choose one.
// The air and the wind beside it (docs/weather.md), each in words. In the
// line, what its room allows (`room`, StatusLine.qml), in this order: the air
// from moderate on, now or ahead ("Air: moderate", "Air: moderate from 12:00"), the wind now (an arrow that shows where
// it goes, and where it comes from in words; nothing when calm), its gusts
// when they matter, then good or fair air. A phone's line, 44 points high,
// says the air from moderate on under the temperature when it does not fit
// beside it. In the pop-up, both under each
// hour and part of a day, the chance of rain behind a raindrop, one line for
// effort outdoors only when something is high, what sets the air's level and
// what its scale is. The air's switch is Settings ▸ Display ▸ Weather's.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

LineButton {
    id: applet

    required property var sioul
    // Its pop-up under it, the line at the window's top (a computer's title bar); else above it.
    property bool below: false
    // The status line it sits in: its pop-up never covers it (LinePopup.qml).
    property Item bar: null
    readonly property var shown: applet.sioul.forecast ? JSON.parse(applet.sioul.forecast) : null
    readonly property var now: applet.shown && applet.shown.view.now ? applet.shown.view.now : null
    // Now alone in the line, on every width (the redesign of « now », choice 10); the hours on a click.
    readonly property var hours: []
    property bool choosing: false
    readonly property var places: applet.sioul.placesFound ? JSON.parse(applet.sioul.placesFound) : []
    // The air quality asked for (`[weather] air_quality`, on unless set off: Settings ▸ Display).
    readonly property bool airOn: applet.shown === null || applet.shown.air_on !== false
    // The air over the hour under way and the next four; null without it.
    readonly property var air: applet.airOn && applet.shown && applet.shown.view.air ? applet.shown.view.air : null
    // The wind now, as wind.rs says it; null when the forecast does not, or is a day old: an old
    // hour's wind is not now's (the pop-up's rows keep it, with when it was fetched).
    readonly property var wind: applet.now && applet.now.wind && applet.shown.view.aged !== true ? applet.now.wind : null
    // When a forecast some hours old was fetched, in words; "" before.
    readonly property string fetched: applet.shown && applet.shown.view.fetched ? applet.shown.view.fetched : ""
    // The width the line can give it (StatusLine.qml): the rest shows only within it.
    property real room: 10000
    // Reckoned from what each part asks, whole pixels as the layout gives them, never from what
    // is shown. Its icon and temperature alone; the air's words; the least it asks for: with the air from
    // moderate on, but on a phone's line, where they too wait for room.
    readonly property real bareWidth: applet.leftPadding + applet.rightPadding + 16 + (applet.text !== "" ? 4 + Math.ceil(temperature.implicitWidth) : 0)
    readonly property real airWidth: 12 + Math.ceil(airShort.implicitWidth)
    // A phone's line, at the window's bottom; a computer's narrow window keeps its line at the top.
    readonly property bool phoneLine: applet.compact && !applet.below
    readonly property bool airMatters: applet.air !== null && applet.air.matters === true
    readonly property real leastWidth: applet.bareWidth + (applet.airMatters && !applet.phoneLine ? applet.airWidth : 0)
    readonly property bool airFirst: applet.airMatters && (!applet.phoneLine || applet.room >= applet.bareWidth + applet.airWidth)
    // On a phone's line, under the temperature, cut short at the end past the room; its name whole.
    // The worse air ahead only whole: without its hour, it would read as now's; short of that,
    // now's own, from moderate on.
    readonly property bool airUnder: applet.airMatters && !applet.airFirst && applet.phoneLine && applet.room >= applet.leastUnder
    readonly property real leastUnder: applet.airAhead && !applet.airNowMatters ? applet.wholeUnder : 80
    readonly property bool airAhead: applet.airMatters && applet.now !== null && applet.now.air !== applet.air.short
    readonly property bool airNowMatters: applet.now !== null && ["moderate", "poor", "very-poor", "extremely-poor"].indexOf(applet.now.air_band) >= 0
    readonly property real wholeUnder: applet.leftPadding + applet.rightPadding + Math.ceil(airShort.implicitWidth)
    readonly property bool airNowUnder: applet.airAhead && applet.airNowMatters && applet.room < applet.wholeUnder
    readonly property real windNeeds: applet.bareWidth + (applet.airFirst ? applet.airWidth : 0) + 12 + 14 + 4 + Math.ceil(windWords.implicitWidth)
    // Said in the line: the wind, unless calm; its gusts; the air.
    readonly property bool windSaid: applet.wind !== null && !applet.wind.calm && applet.room >= applet.windNeeds
    readonly property bool gustsSaid: applet.windSaid && applet.wind.gusts !== "" && applet.room >= applet.windNeeds + Math.ceil(windGusts.implicitWidth)
    readonly property bool airSaid: applet.airFirst || (applet.air !== null && !applet.airMatters
        && applet.room >= (applet.windSaid ? applet.windNeeds + (applet.gustsSaid ? Math.ceil(windGusts.implicitWidth) : 0) : applet.bareWidth) + applet.airWidth)
    // The line for effort outdoors, "" when nothing is high (or a forecast an older Sioul kept).
    readonly property string effort: applet.air && applet.air.effort ? applet.air.effort : ""
    // The pop-up, once made (for the tests and the window's images).
    readonly property var popup: popupLoader.item

    // For the window's images: the forecast open, then as an image.
    function openForecast() {
        applet.choosing = false
        applet.openPopup()
    }

    function grab(path) {
        applet.popup.contentItem.grabToImage(result => result.saveToFile(path))
    }

    function openPopup() {
        popupLoader.active = true
        applet.popup.open()
    }

    // The air's colour, a help beside its word, never alone: muted while good or fair, then
    // warm, then the stronger of the two, each read on the window's grounds.
    function airColour(band) {
        return ["poor", "very-poor", "extremely-poor"].indexOf(band) >= 0 ? applet.theme.forged : band === "moderate" ? applet.theme.warm : applet.theme.muted
    }

    // What the line says of now beyond the sky, whole whatever its room: the wind, the air, the
    // line for effort, when an old forecast was fetched. For screen readers and the tip.
    readonly property var also: [applet.wind ? applet.wind.said : "", applet.air ? applet.air.short : "", applet.effort, applet.fetched].filter(s => s !== "")

    // Its icon and the temperature, narrow too.
    display: AbstractButton.TextBesideIcon
    icon.name: applet.now ? applet.now.icon : "weather-none-available-symbolic"
    text: applet.now ? applet.now.temperature : ""
    name: applet.now ? [applet.now].concat(applet.hours).map(s => s.label + ": " + s.words + ", " + s.temperature).join("; ") + applet.also.map(s => ". " + s).join("") : applet.sioul.text("weather-choose")
    tip: applet.now ? applet.sioul.textWith(applet.hours.length > 0 ? "weather-tip-hours" : "weather-tip", "place", applet.shown.place) + "\n" + applet.now.words + applet.also.map(s => "\n" + s).join("") : applet.sioul.text("weather-choose")
    menuOpen: popupLoader.item !== null && (popupLoader.item as Popup).opened
    onChosen: {
        applet.choosing = applet.shown === null
        applet.openPopup()
    }

    implicitHeight: applet.airUnder ? 44 : 28
    contentItem: ColumnLayout {
        spacing: 0

        RowLayout {
            spacing: 4

            Label {
                visible: applet.hours.length > 0
                text: applet.now ? applet.now.label : ""
                textFormat: Text.PlainText
                font.pixelSize: 11
                color: applet.theme.muted
            }
            Icon {
                iconName: applet.icon.name
                color: applet.theme.muted
                size: 16
            }
            Label {
                id: temperature

                visible: applet.text !== ""
                text: applet.text
                textFormat: Text.PlainText
                color: applet.theme.muted
                font.features: { "tnum": 1 }
            }
            // Hour by hour: its time, small, then the same icon and temperature.
            Repeater {
                model: applet.hours

                delegate: RowLayout {
                    id: hour

                    required property var modelData

                    Layout.leftMargin: 8
                    spacing: 3

                    Label {
                        text: hour.modelData.label
                        textFormat: Text.PlainText
                        font.pixelSize: 11
                        font.features: { "tnum": 1 }
                        color: applet.theme.muted
                    }
                    Icon {
                        iconName: hour.modelData.icon
                        color: applet.theme.muted
                        size: 14
                    }
                    Label {
                        text: hour.modelData.temperature
                        textFormat: Text.PlainText
                        color: applet.theme.muted
                        font.features: { "tnum": 1 }
                    }
                }
            }
            // The wind now: the arrow shows where it goes, the words where it comes from.
            Icon {
                objectName: "windArrow"
                visible: applet.windSaid && applet.wind.to !== null
                Layout.leftMargin: 8
                iconName: "sioul-wind"
                color: applet.theme.text
                size: 14
                rotation: applet.wind && applet.wind.to !== null ? applet.wind.to : 0
            }
            Label {
                id: windWords

                objectName: "windWords"
                visible: applet.windSaid
                Layout.leftMargin: applet.wind && applet.wind.to !== null ? 0 : 8
                text: applet.wind ? applet.wind.text : ""
                textFormat: Text.PlainText
                font.pixelSize: 11
                color: applet.theme.muted
            }
            Label {
                id: windGusts

                objectName: "windGusts"
                visible: applet.gustsSaid
                Layout.leftMargin: -4
                text: applet.wind ? ", " + applet.wind.gusts : ""
                textFormat: Text.PlainText
                font.pixelSize: 11
                color: applet.theme.text
            }
            // The air, in words: "Air: moderate".
            Label {
                id: airShort

                objectName: "airShort"
                visible: applet.airSaid
                Layout.leftMargin: 8
                text: applet.air ? applet.air.short : ""
                textFormat: Text.PlainText
                font.pixelSize: 11
                color: applet.airColour(applet.air ? applet.air.band : "")
            }
        }
        // A phone's line: the air under the temperature.
        Label {
            objectName: "airUnder"
            visible: applet.airUnder
            Layout.preferredWidth: Math.min(implicitWidth, applet.room - applet.leftPadding - applet.rightPadding)
            text: applet.airNowUnder ? applet.now.air : airShort.text
            textFormat: Text.PlainText
            elide: Text.ElideRight
            font.pixelSize: 11
            color: applet.airNowUnder ? applet.airColour(applet.now.air_band) : airShort.color
            Accessible.ignored: true
        }
    }

    // Made the first time it opens, its rows with it.
    Loader {
        id: popupLoader

        active: false
        sourceComponent: LinePopup {
            id: popup

            theme: applet.theme
            anchor: applet
            edgeItem: applet.bar
            below: applet.below
            // Inside the window always (LinePopup.qml).
            wanted: 400
            onClosed: {
                // Its field lets the focus go: kept, it would raise a phone's keyboard over the
                // forecast the next time it opens.
                placeName.focus = false
                applet.choosing = false
            }

            // The forecast.
            ColumnLayout {
                visible: !applet.choosing && applet.shown !== null
                Layout.fillWidth: true
                spacing: 4

                Label {
                    Layout.fillWidth: true
                    text: applet.shown ? applet.shown.place : ""
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    font.weight: Font.DemiBold
                    color: applet.theme.text
                }
                Label {
                    objectName: "weatherFetched"
                    visible: applet.fetched !== ""
                    Layout.fillWidth: true
                    text: applet.fetched
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: applet.theme.text
                }
                Repeater {
                    model: applet.shown ? (applet.now ? [applet.now] : []).concat(applet.shown.view.hours).concat(applet.shown.view.parts) : []

                    delegate: ColumnLayout {
                        id: slot

                        required property var modelData
                        readonly property var wind: slot.modelData.wind ? slot.modelData.wind : null
                        readonly property string air: applet.air !== null && slot.modelData.air ? slot.modelData.air : ""

                        objectName: "weatherRow"
                        Layout.fillWidth: true
                        Layout.bottomMargin: 4
                        spacing: 0

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 8

                            Label {
                                Layout.preferredWidth: 150
                                text: slot.modelData.label
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                color: applet.theme.muted
                            }
                            Icon {
                                iconName: slot.modelData.icon
                                color: applet.theme.text
                                size: 16
                                tip: slot.modelData.words
                            }
                            Label {
                                Layout.fillWidth: true
                                text: slot.modelData.temperature
                                textFormat: Text.PlainText
                                color: applet.theme.text
                                font.features: { "tnum": 1 }
                            }
                            // The chance of rain behind a raindrop, from 20 %; the cell kept for the column.
                            Row {
                                Layout.preferredWidth: 52
                                spacing: 2
                                layoutDirection: Qt.RightToLeft

                                Label {
                                    text: slot.modelData.rain
                                    textFormat: Text.PlainText
                                    color: applet.theme.muted
                                    font.features: { "tnum": 1 }
                                }
                                Icon {
                                    objectName: "rainIcon"
                                    visible: slot.modelData.rain !== ""
                                    anchors.verticalCenter: parent.verticalCenter
                                    iconName: "raindrop-symbolic"
                                    color: applet.theme.muted
                                    size: 12
                                    tip: slot.modelData.rain_said || ""
                                }
                            }
                        }
                        // Under it, the wind then, its arrow in a column of its own so that the hours
                        // compare at a glance; and the air, over a part of a day its worst hour's: at
                        // the row's end, or under the wind where both do not fit (a narrow phone).
                        GridLayout {
                            id: beneath

                            readonly property bool tight: 14 + rowWind.implicitWidth + rowAir.implicitWidth + 2 * beneath.columnSpacing > slot.width

                            visible: slot.wind !== null || slot.air !== ""
                            Layout.fillWidth: true
                            columns: 3
                            columnSpacing: 6
                            rowSpacing: 0

                            Item {
                                implicitWidth: 14
                                implicitHeight: 14
                                Layout.row: 0
                                Layout.column: 0
                                Layout.alignment: Qt.AlignTop

                                Icon {
                                    objectName: "rowArrow"
                                    visible: slot.wind !== null && slot.wind.to !== null
                                    anchors.centerIn: parent
                                    iconName: "sioul-wind"
                                    color: applet.theme.text
                                    size: 14
                                    rotation: slot.wind && slot.wind.to !== null ? slot.wind.to : 0
                                }
                            }
                            Label {
                                id: rowWind

                                objectName: "rowWind"
                                Layout.row: 0
                                Layout.column: 1
                                Layout.columnSpan: beneath.tight ? 2 : 1
                                Layout.fillWidth: true
                                text: slot.wind ? slot.wind.text + (slot.wind.gusts !== "" ? ", " + slot.wind.gusts : "") : ""
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                font.pixelSize: 12
                                font.features: { "tnum": 1 }
                                color: applet.theme.muted
                                Accessible.name: slot.wind ? slot.wind.said : ""
                            }
                            Label {
                                id: rowAir

                                objectName: "rowAir"
                                visible: slot.air !== ""
                                Layout.row: beneath.tight ? 1 : 0
                                Layout.column: beneath.tight ? 1 : 2
                                Layout.alignment: Qt.AlignTop
                                text: slot.air
                                textFormat: Text.PlainText
                                font.pixelSize: 12
                                color: applet.airColour(slot.modelData.air_band || "")
                            }
                        }
                    }
                }
                Label {
                    visible: applet.shown !== null && applet.now === null
                    text: applet.sioul.text("weather-none")
                    color: applet.theme.muted
                }
                // Effort outdoors, only when something is high: the air, a pollen, desert dust.
                Label {
                    objectName: "effortLine"
                    visible: applet.effort !== ""
                    Layout.fillWidth: true
                    Layout.topMargin: 4
                    text: applet.effort
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: applet.theme.text
                }
                // What sets the air's level, and what that level is.
                Label {
                    objectName: "airLeads"
                    visible: applet.air !== null && (applet.air.leads || "") !== ""
                    Layout.fillWidth: true
                    Layout.topMargin: 4
                    text: applet.air ? applet.air.leads || "" : ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 12
                    color: applet.theme.text
                }
                Label {
                    objectName: "airScale"
                    visible: applet.air !== null
                    Layout.fillWidth: true
                    text: applet.sioul.text("air-scale")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 11
                    color: applet.theme.muted
                }
                // Credited where shown, as its licence asks.
                Label {
                    objectName: "weatherCredit"
                    Layout.topMargin: 4
                    text: "<a href=\"https://open-meteo.com/\">" + applet.theme.escaped(applet.shown ? applet.shown.credit : "") + "</a>"
                    // Qt colours the links of a StyledText alone as `linkColor` says.
                    textFormat: Text.StyledText
                    font.pixelSize: 11
                    color: applet.theme.muted
                    linkColor: applet.theme.muted
                    onLinkActivated: link => Qt.openUrlExternally(link)
                }
                // Credited where shown, as the air's licences ask.
                Label {
                    objectName: "airCredit"
                    visible: applet.air !== null
                    Layout.fillWidth: true
                    text: "<a href=\"https://open-meteo.com/en/docs/air-quality-api\">" + applet.theme.escaped(applet.air ? applet.air.credit : "") + "</a>"
                    // Qt colours the links of a StyledText alone as `linkColor` says.
                    textFormat: Text.StyledText
                    wrapMode: Text.Wrap
                    font.pixelSize: 11
                    color: applet.theme.muted
                    linkColor: applet.theme.muted
                    onLinkActivated: link => Qt.openUrlExternally(link)
                }
                // The place is chosen here; the air's switch is Settings ▸ Display's.
                Button {
                    flat: true
                    text: applet.sioul.text("weather-change")
                    onClicked: applet.choosing = true
                }
            }

            // Choosing a place: a name, then the place among its namesakes.
            ColumnLayout {
                visible: applet.choosing || applet.shown === null
                Layout.fillWidth: true
                spacing: 6

                Label {
                    text: applet.sioul.text("weather-choose")
                    font.weight: Font.DemiBold
                    color: applet.theme.text
                }
                TextField {
                    id: placeName

                    objectName: "weatherPlaceName"
                    Layout.fillWidth: true
                    placeholderText: applet.sioul.text("weather-search")
                    onAccepted: {
                        if (placeName.text.trim() !== "")
                            applet.sioul.findPlaces(placeName.text.trim())
                    }
                }
                Repeater {
                    model: Array.isArray(applet.places) ? applet.places : []

                    delegate: ItemDelegate {
                        id: found

                        required property var modelData

                        Layout.fillWidth: true
                        text: applet.theme.plain(found.modelData.name).replace(/&/g, "&&")
                        onClicked: {
                            applet.sioul.setWeatherPlace(found.modelData.name, found.modelData.latitude, found.modelData.longitude)
                            applet.choosing = false
                            popup.close()
                        }
                    }
                }
                Label {
                    visible: !Array.isArray(applet.places) && applet.places.error !== undefined
                    Layout.fillWidth: true
                    text: Array.isArray(applet.places) ? "" : applet.places.error || ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: applet.theme.warm
                }
                Label {
                    Layout.fillWidth: true
                    text: applet.sioul.text("weather-privacy")
                    wrapMode: Text.Wrap
                    font.pixelSize: 11
                    color: applet.theme.muted
                }
            }
        }
    }
}

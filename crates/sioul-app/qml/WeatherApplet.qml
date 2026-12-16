// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The weather in the status line, in one colour, a button of the line
// (LineButton.qml): now alone, as an icon and a temperature, on every width
// (the redesign of « now », choice 10: the bar keeps what now is for in
// sight); a tip says what it is. On a click, the next four
// hours, then the parts of the days to come, and where the data comes from.
// Without a place, a quiet icon that offers to choose one.
// The air beside it (docs/weather.md): in the line, its band in two words
// only from moderate on, never on a narrow window; in the pop-up, its level
// as an icon beside each hour and part of a day (AirLevel.qml), the chance
// of rain behind a raindrop, and one line for effort outdoors only when
// something is high. Its switch is Settings ▸ Display ▸ Weather's.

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
    // Said in the line itself only from moderate on, where there is room.
    readonly property bool airSaid: applet.air !== null && applet.air.matters && !applet.compact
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
        popupLoader.item.contentItem.grabToImage(result => result.saveToFile(path))
    }

    function openPopup() {
        popupLoader.active = true
        popupLoader.item.open()
    }

    // Its icon and the temperature, narrow too.
    display: AbstractButton.TextBesideIcon
    icon.name: applet.now ? applet.now.icon : "weather-none-available-symbolic"
    text: applet.now ? applet.now.temperature : ""
    name: applet.now ? [applet.now].concat(applet.hours).map(s => s.label + ": " + s.words + ", " + s.temperature).join("; ") + (applet.effort !== "" ? ". " + applet.effort : "") : applet.sioul.text("weather-choose")
    tip: applet.now ? applet.sioul.textWith(applet.hours.length > 0 ? "weather-tip-hours" : "weather-tip", "place", applet.shown.place) + "\n" + applet.now.words + (applet.effort !== "" ? "\n" + applet.effort : "") : applet.sioul.text("weather-choose")
    menuOpen: popupLoader.item !== null && (popupLoader.item as Popup).opened
    onChosen: {
        applet.choosing = applet.shown === null
        applet.openPopup()
    }

    contentItem: RowLayout {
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
        // The air, in two words, from moderate on.
        Label {
            objectName: "airShort"
            visible: applet.airSaid
            Layout.leftMargin: 8
            text: applet.air ? applet.air.short : ""
            textFormat: Text.PlainText
            font.pixelSize: 11
            color: applet.theme.muted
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
            wanted: 360
            onClosed: applet.choosing = false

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
                Repeater {
                    model: applet.shown ? (applet.now ? [applet.now] : []).concat(applet.shown.view.hours).concat(applet.shown.view.parts) : []

                    delegate: RowLayout {
                        id: slot

                        required property var modelData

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
                        // The air then, its level as an icon; over a part of a day, its worst hour's.
                        AirLevel {
                            id: airLevel

                            objectName: "airLevel"
                            theme: applet.theme
                            visible: applet.air !== null && airLevel.band !== ""
                            band: slot.modelData.air_band || ""
                            name: slot.modelData.air || ""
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
                // Credited where shown, as its licence asks.
                Label {
                    Layout.topMargin: 4
                    text: "<a href=\"https://open-meteo.com/\">" + applet.theme.escaped(applet.shown ? applet.shown.credit : "") + "</a>"
                    textFormat: Text.RichText
                    font.pixelSize: 11
                    color: applet.theme.muted
                    linkColor: applet.theme.muted
                    onLinkActivated: link => Qt.openUrlExternally(link)
                }
                // Credited where shown, as the air's licences ask.
                Label {
                    visible: applet.air !== null
                    Layout.fillWidth: true
                    text: "<a href=\"https://open-meteo.com/en/docs/air-quality-api\">" + applet.theme.escaped(applet.air ? applet.air.credit : "") + "</a>"
                    textFormat: Text.RichText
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

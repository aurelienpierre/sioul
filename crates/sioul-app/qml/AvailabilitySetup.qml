// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Agenda ⚙ ▸ Your availability (design-availability-sharing §4; docs/client.md,
// "Sharing your availability"): what you give of your time, and to whom.
// First, for each Nextcloud, what its users see without being asked, and
// whether your working hours go there. Then one card per availability: its
// name, its agendas (with their words), what its busy times show (how far
// ahead, a year unless shortened, and the words that leave an agenda's
// placeholder events out, one press away), one line per
// share saying who sees what and who keeps it up to date, its link with Copy, Open for a booking
// page, and Stop (with Undo). "Share with…" asks only who: a person, a group,
// anyone with a link, a booking tool; Sioul names the way it will use and
// why (its server's own first), and Share makes it. "New availability…"
// gives a name and picks the agendas, none ticked. Every change is the
// window's (`servers`); the answers of the servers come as
// `agendaShared("availability", …)`.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: avail

    required property var sioul
    required property var theme
    // The row's sentence, said once above.
    property string about: ""
    property var view: ({ head: [], items: [], agendas: [], accounts: [] })
    property string viewText: ""
    property string problem: ""
    // The card whose "Share with…" is open, by id; "" none.
    property string asking: ""
    // "New availability…" open.
    property bool making: false
    // The card whose "What these busy times show" is open, by id; "" none. Kept here, so that
    // reading again after a save leaves it open.
    property string counting: ""

    readonly property var audiences: ["person", "group", "link", "booking"]
    // The saves asked and not yet told, by token: what to do once told (or null).
    property var saves: ({})
    property int saveCount: 0

    // A save handed to Sioul's settings writer (never written on the window's thread); told by
    // `agendaShared("availability-saved", {token, id, problem})`, then read again, `then(answer)`.
    function save(asked, then) {
        avail.saveCount += 1
        const token = "availability-" + avail.saveCount
        const saves = Object.assign({}, avail.saves)
        saves[token] = then || null
        avail.saves = saves
        avail.sioul.saveAvailability(token, JSON.stringify(asked))
    }

    function saved(text) {
        let answer = {}
        try {
            answer = JSON.parse(text)
        } catch (e) {
            return
        }
        if (!(answer.token in avail.saves))
            return
        const then = avail.saves[answer.token]
        const saves = Object.assign({}, avail.saves)
        delete saves[answer.token]
        avail.saves = saves
        avail.problem = answer.problem || ""
        avail.read()
        if (then)
            then(answer)
    }

    // Read again; `kept`, the same answer changes nothing (the open chooser stays).
    function read(kept) {
        const text = avail.sioul.availability() || "{}"
        if (kept === true && text === avail.viewText)
            return
        avail.viewText = text
        try {
            avail.view = JSON.parse(text)
        } catch (e) {
            avail.view = { head: [], items: [], agendas: [], accounts: [] }
        }
    }

    // A server's own page for a way you set up there: Nextcloud's Calendar
    // (Appointments), Google's calendar (appointment schedules), Fastmail's.
    function pageOf(way, account) {
        if (way === "google-schedule")
            return "https://calendar.google.com/calendar/"
        if (way === "fastmail-link")
            return "https://app.fastmail.com/calendar/"
        const server = (avail.view.head || []).find(h => h.account === account)
        return way === "appointments" && server ? "https://" + server.server + "/index.php/apps/calendar/" : ""
    }

    Connections {
        target: avail.sioul

        function onAgendasChanged() {
            avail.read(true)
        }

        function onAgendaShared(id, answer) {
            if (id === "availability")
                avail.read(true)
            else if (id === "availability-saved")
                avail.saved(answer)
        }
    }

    objectName: "availabilitySetup"
    spacing: 6
    Component.onCompleted: avail.read()

    Label {
        visible: avail.about !== ""
        Layout.fillWidth: true
        text: avail.about
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: avail.theme.muted
    }

    // What each Nextcloud shows without being asked, and your working hours there.
    Repeater {
        model: avail.view.head || []

        delegate: ColumnLayout {
            id: server

            required property var modelData

            Layout.fillWidth: true
            spacing: 2

            Label {
                objectName: "availabilityServerLine"
                Layout.fillWidth: true
                text: server.modelData.line
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: avail.theme.text
            }
            WrapCheckBox {
                objectName: "availabilityHours"
                Layout.fillWidth: true
                text: avail.sioul.textWith("availability-hours", "server", server.modelData.server)
                checked: server.modelData.hours === true
                ToolTip.visible: hovered && server.modelData.propose === true && !checked
                ToolTip.text: avail.sioul.text("availability-hours-proposed")
                onToggled: {
                    avail.problem = avail.sioul.availabilityHours(server.modelData.account, checked)
                    avail.read()
                }
            }
        }
    }

    // One card per availability.
    KeptRows {
        id: cardRows

        keyOf: one => one.id
        list: avail.view.items || []

        delegate: ColumnLayout {
            id: card

            required property int rowKey
            readonly property var modelData: cardRows.entry(card.rowKey)
            readonly property bool open: avail.asking === card.modelData.id
            // "What these busy times show" open: how far ahead, the placeholders' words of each agenda.
            readonly property bool editing: avail.counting === card.modelData.id

            // How far ahead, saved when another is chosen.
            function saveHorizon(days) {
                if (days === Number(card.modelData.horizon))
                    return
                avail.save({ id: card.modelData.id, horizon: days })
            }

            // The placeholders' words of an agenda saved as typed, when they changed.
            function saveNotBusy(place, text) {
                if (text.trim() === ((card.modelData.not_busy || {})[place] || "").trim())
                    return
                const words = {}
                words[place] = text
                avail.save({ id: card.modelData.id, not_busy: words })
            }

            objectName: "availabilityCard"
            Layout.fillWidth: true
            Layout.topMargin: 6
            spacing: 4

            Label {
                objectName: "availabilityName"
                Layout.fillWidth: true
                text: avail.theme.plain(card.modelData.name)
                font.bold: true
                elide: Text.ElideRight
                color: avail.theme.text
            }
            Flow {
                Layout.fillWidth: true
                spacing: 4

                Repeater {
                    model: card.modelData.agendas || []

                    delegate: Label {
                        id: chip

                        required property var modelData
                        // A word that is the agenda's own name is said once.
                        readonly property string word: {
                            const said = (card.modelData.words || {})[chip.modelData.id] || ""
                            return said.trim().toLowerCase() === String(chip.modelData.name).trim().toLowerCase() ? "" : said
                        }

                        objectName: "availabilityChip"
                        leftPadding: 8
                        rightPadding: 8
                        topPadding: 2
                        bottomPadding: 2
                        // The words that leave its placeholders out, folded into its chip (no row of their own).
                        readonly property string notBusy: (card.modelData.not_busy || {})[chip.modelData.id] || ""
                        text: avail.theme.plain(chip.modelData.name) + (chip.word !== "" ? " · " + avail.theme.plain(chip.word) : "") + (chip.notBusy !== "" ? " · " + avail.sioul.textArgs("availability-not-busy-chip", JSON.stringify({ words: avail.theme.plain(chip.notBusy) })) : "")
                        textFormat: Text.PlainText
                        color: avail.theme.text
                        background: Rectangle {
                            radius: avail.theme.radius
                            color: avail.theme.button
                        }
                    }
                }
            }
            // Your times for you (docs/areas.md, "Time for you"): busy for others, never why; on unless switched off.
            WrapCheckBox {
                objectName: "availabilityForYou"
                visible: avail.view.for_you_set === true
                Layout.fillWidth: true
                text: avail.sioul.text("availability-for-you")
                checked: card.modelData.for_you !== false
                onToggled: {
                    avail.save({ id: card.modelData.id, for_you: checked })
                }
            }
            BareButton {
                objectName: "availabilityCounts"
                Layout.fillWidth: true
                Layout.maximumWidth: implicitWidth
                flat: true
                text: (card.editing ? "▾  " : "▸  ") + avail.sioul.text("availability-counts")
                onClicked: avail.counting = card.editing ? "" : card.modelData.id
            }
            ColumnLayout {
                visible: card.editing
                Layout.fillWidth: true
                spacing: 4

                // How far ahead: a year unless shortened; a horizon of before not offered is offered too.
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Label {
                        text: avail.sioul.text("availability-horizon")
                        textFormat: Text.PlainText
                        color: avail.theme.text
                    }
                    PlainComboBox {
                        id: horizonBox

                        readonly property var offered: avail.view.horizons || [14, 30, 60, 90, 180, 365]
                        readonly property int now: Number(card.modelData.horizon) || 365
                        readonly property var days: horizonBox.offered.indexOf(horizonBox.now) >= 0 ? horizonBox.offered : horizonBox.offered.concat([horizonBox.now]).sort((a, b) => a - b)

                        objectName: "availabilityHorizon"
                        Layout.fillWidth: true
                        model: horizonBox.days.map(d => avail.theme.plain(horizonBox.offered.indexOf(d) >= 0 ? avail.sioul.text("availability-ahead-" + d) : avail.sioul.textArgs("availability-ahead-days", JSON.stringify({ days: String(d) }))))
                        currentIndex: horizonBox.days.indexOf(horizonBox.now)
                        Accessible.name: avail.sioul.text("availability-horizon")
                        onActivated: index => card.saveHorizon(horizonBox.days[index])
                    }
                }
                Label {
                    objectName: "availabilityHorizonHelp"
                    Layout.fillWidth: true
                    // Wrapped to the card's width: its words never widen it.
                    Layout.preferredWidth: 0
                    text: avail.sioul.text("availability-horizon-help")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 12
                    color: avail.theme.muted
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 4

                    Label {
                        objectName: "availabilityNotBusyHelp"
                        Layout.fillWidth: true
                        // Wrapped to the card's width: its words never widen it.
                        Layout.preferredWidth: 0
                        text: avail.sioul.text("availability-not-busy-help-short")
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        font.pixelSize: 12
                        color: avail.theme.muted
                    }
                    ManualButton {
                        sioul: avail.sioul
                        theme: avail.theme
                        notes: [{ text: avail.sioul.text("availability-not-busy-help") }]
                    }
                }
                KeptRows {
                    id: placeRows

                    keyOf: agenda => agenda.id
                    list: card.editing ? (card.modelData.agendas || []) : []

                    delegate: ColumnLayout {
                        id: place

                        required property int rowKey
                        readonly property var modelData: placeRows.entry(place.rowKey)

                        Layout.fillWidth: true
                        spacing: 2

                        Label {
                            Layout.fillWidth: true
                            text: avail.theme.plain(place.modelData.name)
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: avail.theme.text
                        }
                        FormField {
                            objectName: "availabilityNotBusy"
                            Layout.fillWidth: true
                            given: [(card.modelData.not_busy || {})[place.modelData.id] || ""]
                            placeholderText: avail.sioul.text("availability-not-busy-placeholder")
                            Accessible.name: avail.theme.plain(place.modelData.name) + ", " + placeholderText
                            onEditingFinished: card.saveNotBusy(place.modelData.id, text)
                        }
                    }
                }
            }
            Repeater {
                model: card.modelData.shares || []

                delegate: ColumnLayout {
                    id: share

                    required property var modelData
                    readonly property bool page: ["appointments", "google-schedule"].indexOf(share.modelData.way) >= 0

                    objectName: "availabilityShareRow"
                    Layout.fillWidth: true
                    spacing: 2

                    Label {
                        objectName: "availabilityShareLine"
                        Layout.fillWidth: true
                        text: share.modelData.line
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: avail.theme.text
                    }
                    Label {
                        objectName: "availabilityKeeper"
                        Layout.fillWidth: true
                        text: share.modelData.keeper
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: avail.theme.muted
                    }
                    LinkLine {
                        objectName: "availabilityLink"
                        visible: share.modelData.link !== ""
                        Layout.fillWidth: true
                        sioul: avail.sioul
                        theme: avail.theme
                        link: share.modelData.link
                    }
                    RowLayout {
                        spacing: 6

                        Button {
                            objectName: "availabilityOpen"
                            visible: share.page && share.modelData.link !== ""
                            text: avail.sioul.text("ui-open")
                            onClicked: Qt.openUrlExternally(share.modelData.link)
                        }
                        Button {
                            objectName: "availabilityStop"
                            text: avail.sioul.text("availability-stop")
                            onClicked: {
                                avail.problem = avail.sioul.stopAvailability(JSON.stringify({ id: card.modelData.id, way: share.modelData.way, account: share.modelData.account, who: share.modelData.who }))
                            }
                        }
                    }
                }
            }
            Button {
                objectName: "availabilityShareWith"
                visible: !card.open
                text: avail.sioul.text("availability-share-with")
                onClicked: avail.asking = card.modelData.id
            }
            Loader {
                active: card.open
                visible: active
                Layout.fillWidth: true

                sourceComponent: Component {
                    AvailabilityChooser {
                        sioul: avail.sioul
                        theme: avail.theme
                        availability: card.modelData.id
                        pageOf: avail.pageOf
                        onDone: shared => {
                            avail.asking = ""
                            avail.read()
                        }
                    }
                }
            }
        }
    }

    // A new availability: a name, and the agendas of yours, none ticked.
    Button {
        objectName: "availabilityNew"
        visible: !avail.making
        Layout.topMargin: 6
        text: avail.sioul.text("availability-new")
        onClicked: avail.making = true
    }
    ColumnLayout {
        id: form

        property var picked: ({})
        property var words: ({})

        visible: avail.making
        Layout.fillWidth: true
        spacing: 4

        TextField {
            id: formName

            objectName: "availabilityNewName"
            Layout.fillWidth: true
            placeholderText: avail.sioul.text("availability-name")
            Accessible.name: placeholderText
        }
        KeptRows {
            id: sourceRows

            keyOf: agenda => agenda.id
            list: avail.view.agendas || []

            delegate: RowLayout {
                id: source

                required property int rowKey
                readonly property var modelData: sourceRows.entry(source.rowKey)

                Layout.fillWidth: true
                spacing: 6

                WrapCheckBox {
                    objectName: "availabilityAgenda"
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    text: avail.theme.plain(source.modelData.name)
                    checked: form.picked[source.modelData.id] === true
                    onToggled: {
                        const next = Object.assign({}, form.picked)
                        next[source.modelData.id] = checked
                        form.picked = next
                    }
                }
                TextField {
                    objectName: "availabilityWord"
                    text: form.words[source.modelData.id] || ""
                    visible: form.picked[source.modelData.id] === true
                    Layout.preferredWidth: 120
                    placeholderText: avail.sioul.text("availability-word")
                    Accessible.name: placeholderText
                    onTextEdited: {
                        const next = Object.assign({}, form.words)
                        next[source.modelData.id] = text
                        form.words = next
                    }
                }
            }
        }
        RowLayout {
            spacing: 8

            Button {
                objectName: "availabilitySave"
                text: avail.sioul.text("ui-save")
                // Waits while a save is on its way: a second press would make a second
                // availability (review 17 R17-7).
                enabled: Object.keys(avail.saves).length === 0
                onClicked: {
                    if (Object.keys(avail.saves).length > 0)
                        return
                    const agendas = Object.keys(form.picked).filter(k => form.picked[k])
                    avail.save({ name: formName.text.trim(), agendas: agendas, words: form.words }, answer => {
                        if (answer.problem)
                            return
                        avail.making = false
                        form.picked = {}
                        form.words = {}
                        formName.text = ""
                        avail.asking = answer.id || ""
                    })
                }
            }
            Button {
                flat: true
                text: avail.sioul.text("ui-cancel")
                onClicked: avail.making = false
            }
        }
    }
    Label {
        objectName: "availabilityProblem"
        visible: avail.problem !== ""
        Layout.fillWidth: true
        text: avail.problem
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: avail.theme.warm
    }
}

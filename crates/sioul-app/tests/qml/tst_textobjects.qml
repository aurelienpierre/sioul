// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Texts as objects on the Texts page (TextsPage.qml; docs/texts.md, "A text
// is an object"), on a stand-in for Sioul, at a computer's width (900) and a
// phone's (412): a text's menu copies it, makes something new from it (Add ▸,
// the one table's entries for a text, each handed to the window with the
// text as its source), ties it to what exists (Link to…) and opens its card
// (Details…); a text written here and not filed yet offers no tie; what is
// tied to a text shows under it, each a link to its thing, and nothing under
// the others; Add ▾ over the conversation starts from its newest text
// received; on a phone, the page writes nothing (the messages app does,
// Reply and an agent's draft open it there) and has no ⚙. What Add makes and
// how it ties are tested in sioul-core (adding.rs) and the app (texts.rs,
// work.rs). Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 900
    height: 700

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        // A device with telephony of its own (a phone): the page reads there and writes nothing.
        property bool telephony: false
        // What Add was asked about, in order (its sources, as JSON read back).
        property var offersAsked: []
        // What each text is tied to (`ask("text-ties")`).
        property var tied: ({})
        // The answers `ask` gave last, by key, as asked.rs keeps them; and how often the
        // window's own `textTies` was called (never: the ties are walked off its thread).
        property var lastAnswers: ({})
        property int windowTies: 0
        // An agent's draft waiting in the conversation.
        property var drafts: []

        signal porchChanged()
        signal sharedIn(string stores)
        signal textsAttached(string attached)
        signal linksChanged()
        signal tiesRead()
        signal answered(string key, string answer)
        // The page asks its view and its conversation off the window's thread (`ask`); the stand-in answers at once.
        function ask(kind, json) {
            if (kind === "texts-view")
                return mock.texts("view", json)
            if (kind === "texts-conversation")
                return mock.texts("conversation", json)
            // As asked.rs: the answer last made for this key at once, the new one later by `answered`.
            if (kind === "text-ties") {
                const key = kind + " " + json
                const given = mock.lastAnswers[key] || ""
                const made = mock.tiesOf(json)
                mock.lastAnswers[key] = made
                if (made !== given)
                    Qt.callLater(() => mock.answered(key, made))
                return given
            }
            return ""
        }

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + ":" + value
        }
        // The one table's entries for a text (sioul_core::adding, `a_text_makes_what_a_message_makes_but_mail`).
        function addOffers(source) {
            // Kept without a change signal: the menu asks this inside its binding, which would loop.
            mock.offersAsked.push(JSON.parse(source))
            return JSON.parse(source).kind === "text" ? JSON.stringify(["task", "event", "note", "contact", "movement"].map(k => ({ kind: k, uses: "text", words: "add-" + k }))) : "[]"
        }
        function textTies(addresses) {
            mock.windowTies += 1
            return mock.tiesOf(addresses)
        }
        function tiesOf(addresses) {
            const out = {}
            for (const a of JSON.parse(addresses))
                if (mock.tied[a])
                    out[a] = mock.tied[a]
            return JSON.stringify(out)
        }
        function texts(verb, json) {
            const args = JSON.parse(json)
            if (verb === "view")
                return JSON.stringify({ can: true, phone: { id: "p", name: "", shared: "", said: "" }, conversations: [{ id: "+33199001234", with: ["+33199001234"], title: "01 99 00 12 34", last: "Message 6", when: "09:06", at: 6, group: false, drafts: mock.drafts.length }], said: "", never: "", empty: "" })
            if (verb === "conversation")
                return JSON.stringify({ id: args.id, title: "01 99 00 12 34", messages: mock.thread(), on_the_way: [], drafts: mock.drafts, can_write: !mock.telephony, on_phone: mock.telephony, group: false, attach: false, attach_said: "" })
            if (verb === "parts")
                return JSON.stringify({ parts: 1, said: "" })
            return "{}"
        }
        // A text's address: made up, as its fingerprint would be.
        function address(n) {
            return "sioul:text/" + String(n).padStart(32, "0")
        }
        // Six texts filed by the phone, theirs odd, yours even; then one written here, not filed yet.
        function thread() {
            const list = []
            for (let n = 1; n <= 6; ++n)
                list.push({ id: "phone/sms-" + n, address: mock.address(n), at: n, when: "09:0" + n, day: "Today", time: "09:0" + n, direction: n % 2 ? "in" : "out", from: "", body: "Message " + n, picture: false, parts: [], deleted: false, key: "", said: null, to: "" })
            list.push({ id: "request/k1", address: "", at: 7, when: "09:07", day: "Today", time: "09:07", direction: "out", from: "", body: "On my way", picture: false, parts: [], deleted: false, key: "k1", said: { text: "Waiting for your phone.", again: false, state: "waiting" }, to: "0199001234" })
            return list
        }
    }

    QtObject {
        id: stand

        property bool compact: false
        property string copied: ""
        property var added: []
        property var linked: []
        property var opened: []

        function copy(text) {
            stand.copied = text
        }
        function addLinked(kind, source) {
            stand.added = stand.added.concat([[kind, source]])
        }
        function linkFrom(source) {
            stand.linked = stand.linked.concat([source])
        }
        function openThing(item) {
            stand.opened = stand.opened.concat([item])
        }
    }

    TextsPage {
        id: page

        anchors.fill: parent
        sioul: mock
        theme: testTheme
        window: stand
    }

    function all(item, test, out) {
        out = out || []
        if (!item)
            return out
        const kids = (item.children || []).concat(item.data || []).concat(item.contentItem ? [item.contentItem] : [])
        if (test(item) && out.indexOf(item) < 0)
            out.push(item)
        for (const kid of kids)
            if (kid && kid !== item && out.indexOf(kid) < 0)
                root.all(kid, test, out)
        return out
    }

    TestCase {
        name: "TextObjects"
        when: windowShown

        function init() {
            mock.telephony = false
            mock.tied = {}
            mock.lastAnswers = {}
            mock.windowTies = 0
            mock.drafts = []
            mock.offersAsked = []
            stand.compact = false
            stand.added = []
            stand.linked = []
            stand.opened = []
            root.width = 900
            page.visible = true
            page.close()
            page.reload()
            page.select("+33199001234")
            wait(100)
        }

        function sized(data) {
            root.width = data.width
            stand.compact = data.compact
            page.close()
            page.select("+33199001234")
            wait(100)
        }

        // A text's menu, opened as a right click or a long press opens it: its first entry, once shown.
        function menuOf(m) {
            page.textMenu(m, m.body)
            let copy = null
            tryVerify(() => (copy = root.all(page.Overlay.overlay, i => i.objectName === "textsCopy" && i.visible)[0] || null) !== null)
            return copy.menu
        }

        // Its entries by their names, Add ▸'s apart.
        function entries(menu) {
            const acts = []
            const added = []
            for (let i = 0; i < menu.count; ++i) {
                const item = menu.itemAt(i)
                if (!item || item.triggered === undefined)
                    continue
                if (item.subMenu) {
                    for (let j = 0; j < item.subMenu.count; ++j)
                        added.push(item.subMenu.itemAt(j))
                } else {
                    acts.push(item)
                }
            }
            return { acts: acts, added: added }
        }

        function widths_data() {
            return [{ tag: "computer", width: 900, compact: false }, { tag: "phone", width: 412, compact: true }]
        }

        // A text's menu: Copy, Add ▸ (a task, an event, a note, their number, a payment,
        // as the table says for a text), Link to… and Details…, each named by its act;
        // each hands the window the text as what it starts from.
        function test_a_text_s_menu_makes_new_things_ties_and_opens_its_card_data() {
            return widths_data()
        }
        function test_a_text_s_menu_makes_new_things_ties_and_opens_its_card(data) {
            sized(data)
            const text = page.messages[0]
            let menu = menuOf(text)
            const found = entries(menu)
            compare(found.acts.map(a => a.objectName), ["textsCopy", "act:link", "textsDetails"])
            compare(found.added.map(a => a.objectName), ["add:task", "add:event", "add:note", "add:contact", "add:movement"])
            verify(mock.offersAsked.some(s => s.kind === "text" && s.uri === text.address), "Add asked about the text by its address")
            found.added[0].triggered()
            compare(stand.added.length, 1)
            compare(stand.added[0][0], "task")
            compare(stand.added[0][1].uri, text.address)
            compare(stand.added[0][1].kind, "text")
            menu.close()
            menu = menuOf(text)
            entries(menu).acts[1].triggered()
            compare(stand.linked.length, 1)
            compare(stand.linked[0].uri, text.address)
            menu.close()
            menu = menuOf(text)
            entries(menu).acts[2].triggered()
            compare(stand.opened.length, 1)
            compare(stand.opened[0].kind, "text")
            compare(stand.opened[0].uri, text.address)
            menu.close()
            // Copy copies its words.
            menu = menuOf(text)
            entries(menu).acts[0].triggered()
            compare(stand.copied, "Message 1")
            menu.close()
        }

        // A text written here that the phone has not filed yet has no address: nothing to tie.
        function test_a_text_not_filed_yet_offers_nothing_to_tie() {
            const request = page.messages[page.messages.length - 1]
            compare(request.address, "")
            const menu = menuOf(request)
            const found = entries(menu)
            verify(!found.acts[1].enabled, "Link to…")
            verify(!found.acts[2].enabled, "Details…")
            compare(found.added.length, 0, "Add ▸ empty")
            verify(found.acts[0].enabled, "Copy still")
            menu.close()
        }

        // What is tied to a text shows under it, each a link opening its thing; nothing under
        // the others; read again once something is tied anywhere.
        function test_ties_show_under_their_text_data() {
            return widths_data()
        }
        function test_ties_show_under_their_text(data) {
            sized(data)
            const thread = findChild(page, "textsThread")
            const shown = () => root.all(thread, c => c.objectName === "textsTies" && c.visible)
            compare(shown().length, 0, "nothing tied yet")
            mock.tied = { [mock.address(2)]: [{ uri: "sioul:task/parcel", kind: "task", title: "Fetch the parcel", detail: "", how: "made", found: true, key: "/tasks/parcel.ics" }] }
            mock.linksChanged()
            tryVerify(() => shown().length === 1)
            compare(mock.windowTies, 0, "the ties are walked off the window's thread")
            const links = root.all(shown()[0], c => c.objectName === "textsTie")
            compare(links.map(l => l.text), ["Fetch the parcel"])
            links[0].activated()
            compare(stand.opened[stand.opened.length - 1].uri, "sioul:task/parcel")
            // Within the thread's width, at a phone's too.
            verify(shown()[0].width <= thread.width)
        }

        // Add ▾ over the conversation: from its newest text received, never the reply after
        // it nor a text not filed yet.
        function test_the_conversation_s_add_starts_from_its_newest_text_received() {
            const add = findChild(page, "textsAdd")
            verify(add !== null && add.visible)
            compare(page.newestText.address, mock.address(5))
            compare(page.sourceOf(page.newestText).kind, "text")
        }

        // On a phone, the page writes nothing: no box, no Attach, no ⚙; Reply opens its
        // messages app at the conversation, and an agent's draft goes there with its words.
        function test_on_a_phone_its_messages_app_writes() {
            mock.telephony = true
            mock.drafts = [{ id: "d1", body: "On my way, ten minutes", when: "09:08" }]
            const opened = []
            page.opener = url => opened.push(url)
            sized({ width: 412, compact: true })
            verify(!findChild(page, "textsDraft").visible, "no box")
            const reply = findChild(page, "textsReplyInApp")
            verify(reply !== null && reply.visible)
            reply.clicked()
            compare(opened, ["sms:+33199001234"])
            page.useDraft(0)
            compare(opened[1], "sms:+33199001234?body=" + encodeURIComponent("On my way, ten minutes"))
            verify(!findChild(page, "textsSettings").visible, "no ⚙: nothing is sent from this page on a phone")
            page.opener = url => Qt.openUrlExternally(url)
        }

        // On a computer, the box and the ⚙ as before, and no messages app's button.
        function test_on_a_computer_the_page_writes() {
            verify(findChild(page, "textsDraft").visible)
            // ⚙ at the head's right, or « Réglages de cette page » in ⋮ when the head folds (ViewHead.qml).
            const head = findChild(page, "textsHead")
            verify(findChild(page, "textsSettings").visible || (head.folded && findChild(page, "viewMore").visible))
            const reply = findChild(page, "textsReplyInApp")
            verify(reply === null || !reply.visible)
        }
    }
}

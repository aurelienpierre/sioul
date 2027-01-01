// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Mail's topics in the window (docs/topics.md), on a stand-in for Sioul:
// "Topic…" (TopicMenu.qml) lists the topics with the message's ticked, gives
// one, takes it off, makes a new one and gives it in one act, and for one
// message offers its sender's rules; the filter (TopicFilter.qml) says which
// topic shows and picks another; Mail ▸ ⚙ ▸ Topics (TopicsSettings.qml)
// lists them with their seeds and rules and names a group Sioul noticed; at
// a phone's 412 points nothing passes the window's edge. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "formwalk.js" as FormWalk

Item {
    id: root

    width: 412
    height: 732

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        // What the window asked of Rust, in order.
        property var asked: []
        property string topicGroups: ""
        // What the device is (`sioul.deviceKind`): "phone", "tablet" or "computer"; "" before Sioul starts.
        property string deviceKind: ""
        // Said in the status line with Undo; the settings read the topics again when it changes.
        property string undoLine: ""
        // Mail's topics changed (`changes`): the views read them again.
        signal topicsChanged()
        readonly property var words: ({ "topic-none": "Aucun thème", "topic-new": "Nouveau thème…", "topic-make": "Le créer", "topic-filter-all": "Tous les thèmes", "topics-name-it": "Le nommer", "topics-rename": "Renommer", "topics-remove": "Retirer", "topics-add": "Ajouter un thème" })

        function text(key) {
            return mock.words[key] || key
        }
        function textWith(key, name, value) {
            return key + ":" + value
        }
        function textCounted(key, n) {
            return key + ":" + n
        }
        function topics() {
            return JSON.stringify([
                { id: "choir", name: "Chorale de la vallée et ses répétitions du jeudi soir", seeds: "D’après le dossier Chorale.", senders: [["chef@chorale.example", "always"]] },
                { id: "tax", name: "Impôts", seeds: "", senders: [] }
            ])
        }
        function tagMessages(keys, topic) {
            mock.asked = mock.asked.concat([["tag", keys, topic]])
        }
        function newTopic(keys, name) {
            mock.asked = mock.asked.concat([["new", keys, name]])
            return ""
        }
        function senderTopic(key, topic, rule) {
            mock.asked = mock.asked.concat([["sender", key, topic, rule]])
        }
        function renameTopic(topic, name) {
            mock.asked = mock.asked.concat([["rename", topic, name]])
            return ""
        }
        function removeTopic(topic) {
            mock.asked = mock.asked.concat([["remove", topic]])
        }
        function forgetSenderTopic(address, topic) {
            mock.asked = mock.asked.concat([["forget", address, topic]])
        }
        function findTopicGroups() {
            mock.topicGroups = JSON.stringify({ state: "done",
                groups: [{ size: 42, senders: 3, names: ["Opérateur Exemple", "Service client"], subjects: ["Votre facture de novembre"], proposed: "Téléphone et internet", proposed_by: "sites" },
                         { size: 20, senders: 2, names: ["Jeanne Martin", "Paul Durand"], subjects: ["Dimanche"], proposed: "", proposed_by: "" }],
                senders: [{ size: 30, senders: 1, names: ["Jeanne Martin"], subjects: ["Programme"], proposed: "", proposed_by: "" }] })
        }
        function topicPresets() {
            return JSON.stringify([{ id: "bank", name: "Banque" }, { id: "phone-internet", name: "Téléphone et internet" }])
        }
        function startTopicPreset(id) {
            mock.asked = mock.asked.concat([["preset", id]])
            return ""
        }
        function nameTopicSender(index, name) {
            mock.asked = mock.asked.concat([["always", index, name]])
            return ""
        }
        function nameTopicGroup(index, name) {
            mock.asked = mock.asked.concat([["name", index, name]])
            return ""
        }
    }

    Button {
        id: anchor

        text: "Thème…"
        y: 20
    }

    Component {
        id: menuComponent

        TopicMenu {
            sioul: mock
            theme: testTheme
        }
    }

    Component {
        id: filterComponent

        TopicFilter {
            sioul: mock
            theme: testTheme
            y: 60
        }
    }

    Component {
        id: settingsComponent

        TopicsSettings {
            sioul: mock
            theme: testTheme
            width: 412
        }
    }

    Component {
        id: spyComponent

        SignalSpy {}
    }

    TestCase {
        name: "Topics"
        when: windowShown

        function init() {
            mock.asked = []
            mock.topicGroups = ""
        }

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

        // Opened and laid out: a layout's or a Flow's children all sit at 0, 0 until polished.
        function shown(menu) {
            tryCompare(menu, "opened", true)
            waitForItemPolished(menu.contentItem)
        }

        function named(item, name) {
            return all(item, i => i.objectName === name)[0] || all(root.Overlay.overlay, i => i.objectName === name)[0] || null
        }

        // Within the window's 412 points, its edges included.
        function inside(item) {
            const at = item.mapToItem(root, 0, 0)
            verify(at.x >= 0 && at.x + item.width <= root.width + 0.5, item.objectName + " passes the edge: " + at.x + " + " + item.width)
        }

        // Typed in key by key, no field loses the keyboard, its words or its caret (formwalk.js).
        function test_typing_keeps_every_field() {
            const settings = createTemporaryObject(settingsComponent, root)
            waitForRendering(settings)
            compare(FormWalk.typingLost(this, 1, () => [settings], { between: () => mock.topicsChanged() }), [])
        }

        // One message: its topic ticked; another given at a tap; its sender's rules for its topic.
        function test_a_message_is_given_a_topic() {
            const menu = createTemporaryObject(menuComponent, root)
            menu.openAt(anchor, "[[\"/m/1\"]]", "/m/1", "choir")
            shown(menu)
            const choir = named(menu.contentItem, "topicChoice:choir")
            verify(choir.checked)
            inside(menu.contentItem)
            verify(named(menu.contentItem, "topicAlways").visible && named(menu.contentItem, "topicNever").visible)
            mouseClick(named(menu.contentItem, "topicChoice:tax"))
            compare(mock.asked[0], ["tag", "[[\"/m/1\"]]", "tax"])
            tryCompare(menu, "opened", false)
            menu.openAt(anchor, "[[\"/m/1\"]]", "/m/1", "choir")
            shown(menu)
            mouseClick(named(menu.contentItem, "topicAlways"))
            compare(mock.asked[1], ["sender", "/m/1", "choir", "always"])
            tryCompare(menu, "opened", false)
            menu.openAt(anchor, "[[\"/m/1\"]]", "/m/1", "choir")
            shown(menu)
            mouseClick(named(menu.contentItem, "topicNone"))
            compare(mock.asked[2], ["tag", "[[\"/m/1\"]]", ""])
        }

        // Several messages: no rule for a sender; "New topic…" makes it and gives it in one act.
        function test_several_messages_and_a_new_topic() {
            const menu = createTemporaryObject(menuComponent, root)
            menu.openAt(null, "[\"/m/1\",\"/m/2\"]", "", "")
            shown(menu)
            verify(!named(menu.contentItem, "topicAlways").visible)
            mouseClick(named(menu.contentItem, "topicNew"))
            const field = named(menu.contentItem, "topicNewName")
            verify(field.visible)
            waitForItemPolished(menu.contentItem)
            field.text = "Club de lecture"
            mouseClick(named(menu.contentItem, "topicMake"))
            compare(mock.asked[0], ["new", "[\"/m/1\",\"/m/2\"]", "Club de lecture"])
            tryCompare(menu, "opened", false)
        }

        // The topics themselves are renamed and removed in Mail ⚙ ▸ Topics alone (24 November
        // 2026): the menu gives a topic, makes one, and says its sender's rules; nothing renames.
        function test_the_menu_renames_and_removes_nothing() {
            const menu = createTemporaryObject(menuComponent, root)
            menu.openAt(anchor, "[[\"/m/1\"]]", "/m/1", "choir")
            shown(menu)
            for (const name of ["topicEdit", "topicRename:tax", "topicRemove:choir", "topicEditDone"])
                verify(named(menu.contentItem, name) === null, name)
            verify(named(menu.contentItem, "topicChoice:tax") !== null && named(menu.contentItem, "topicNew").visible)
            verify(named(menu.contentItem, "topicAlways").visible, "its sender's rules stay")
        }

        // The filter says which topics show and unfolds them all as boxes ticked together
        // (topics never exclude each other, R5-3); « Tous les thèmes » clears them.
        function test_the_filter_picks_a_topic() {
            const filter = createTemporaryObject(filterComponent, root)
            const button = named(filter, "topicFilter")
            // At rest its name, the filters' tag icon, not set (the views' one head, 22 December 2026).
            compare(button.text, mock.text("view-filter-category"))
            verify(button.iconName === "tag" && !button.chosen)
            const picked = createTemporaryObject(spyComponent, root, { target: filter, signalName: "picked" })
            filter.unfold()
            const tax = named(filter, "topicFilter:tax")
            tryVerify(() => tax.visible)
            verify(tax instanceof CheckBox, "a box to tick, never a button")
            verify(!named(filter, "topicFilter:all").visible, "nothing ticked: nothing to clear")
            mouseClick(tax)
            compare(picked.count, 1)
            compare(picked.signalArguments[0][0], ["tax"])
            filter.chosen = ["tax"]
            verify(tax.checked)
            verify(button.text.indexOf("Impôts") === 0 && button.chosen, "the category chosen, in the selected look")
            // A second one ticked: both, in the list's order.
            const choir = named(filter, "topicFilter:choir")
            mouseClick(choir)
            compare(picked.signalArguments[1][0].slice().sort(), ["choir", "tax"])
            filter.chosen = ["choir", "tax"]
            verify(button.text.indexOf("Impôts") >= 0 && button.chosen, "both said")
            const all = named(filter, "topicFilter:all")
            verify(all.visible)
            mouseClick(all)
            compare(picked.signalArguments[2][0], [], "every message again")
            inside(button)
        }

        // The settings list the topics, their seeds and rules; Remove and ×; a group named.
        function test_the_settings_and_a_group_named() {
            const page = createTemporaryObject(settingsComponent, root)
            waitForItemPolished(page)
            // The offered presets side by side once the Flow has placed them.
            tryVerify(() => named(page, "topicPreset:phone-internet").x > named(page, "topicPreset:bank").x || named(page, "topicPreset:phone-internet").y > named(page, "topicPreset:bank").y)
            verify(named(page, "topicRow:choir") !== null && named(page, "topicRow:tax") !== null)
            // Each topic's icon and colour, by the one editing block (docs/looks.md).
            verify(named(page, "topicLook:choir") !== null && named(page, "topicLook:choir").visible)
            mouseClick(named(page, "topicRemove:tax"))
            compare(mock.asked[0], ["remove", "tax"])
            // A topic Sioul knows, started in one tap.
            mouseClick(named(page, "topicPreset:bank"))
            compare(mock.asked[1], ["preset", "bank"])
            mock.asked = mock.asked.slice(0, 1)
            mouseClick(named(page, "topicGroupsLook"))
            tryVerify(() => named(page, "topicGroupName:0") !== null && named(page, "topicGroupName:0").visible)
            waitForItemPolished(page)
            mouseClick(named(page, "topicGroupName:0"))
            compare(named(page, "topicGroupField:0").text, "Téléphone et internet", "the name proposed")
            named(page, "topicGroupField:0").text = "Téléphone"
            waitForItemPolished(page)
            mouseClick(named(page, "topicGroupMake:0"))
            compare(mock.asked[1], ["name", 0, "Téléphone"])
            // A group of persons: no name proposed, and the page says so.
            mouseClick(named(page, "topicGroupName:1"))
            compare(named(page, "topicGroupField:1").text, "")
            compare(named(page, "topicGroupHow:1").text, "topics-named-none")
            // One sender with much mail, a person: "Always a topic…", no name proposed, the one you write given in one act.
            waitForItemPolished(page)
            mouseClick(named(page, "topicSenderAlways:0"))
            compare(named(page, "topicSenderField:0").text, "")
            named(page, "topicSenderField:0").text = "Chorale"
            waitForItemPolished(page)
            mouseClick(named(page, "topicSenderMake:0"))
            compare(mock.asked[2], ["always", 0, "Chorale"])
            // A small mailbox: no group yet, said so.
            mock.topicGroups = JSON.stringify({ state: "done", waiting: true, groups: [], senders: [] })
            tryCompare(named(page, "topicGroupsNone"), "text", "topics-groups-waiting")
            for (const row of all(page, i => i.objectName.indexOf("topicRow:") === 0))
                inside(row)
        }

        // A group's name half typed as the groups are looked for again: it follows its group to its
        // new place; its group gone, the words go to the field of a new topic.
        function test_a_name_typed_is_its_own_group_s() {
            const page = createTemporaryObject(settingsComponent, root)
            mock.findTopicGroups()
            const found = JSON.parse(mock.topicGroups)
            tryVerify(() => named(page, "topicGroupName:0") !== null)
            waitForItemPolished(page)
            mouseClick(named(page, "topicGroupName:0"))
            keyClick(Qt.Key_A, Qt.ControlModifier)
            keyClick(Qt.Key_W)
            keyClick(Qt.Key_X)
            const another = { size: 60, senders: 4, names: ["Club Exemple"], subjects: ["Le programme"], proposed: "Club", proposed_by: "sites" }
            mock.topicGroups = JSON.stringify({ state: "done", groups: [another].concat(found.groups), senders: found.senders })
            tryVerify(() => named(page, "topicGroupField:1") !== null && named(page, "topicGroupField:1").visible)
            verify(!named(page, "topicGroupField:0").visible, "the one that came is not being named")
            compare(named(page, "topicGroupField:1").text, "wx")
            keyClick(Qt.Key_Y)
            compare(named(page, "topicGroupField:1").text, "wxy")
            mock.topicGroups = JSON.stringify({ state: "done", groups: [another], senders: found.senders })
            tryCompare(named(page, "topicAddName"), "text", "wxy")
            verify(!named(page, "topicGroupField:0").visible)
            verify(mock.asked.every(a => a[0] !== "name"))
        }

        // The groups are looked for where the mail is read whole: a computer or a
        // tablet, never a phone; by what the device is, never its system.
        function test_the_groups_are_looked_for_on_a_tablet_never_a_phone() {
            mock.deviceKind = "phone"
            const page = createTemporaryObject(settingsComponent, root)
            verify(!named(page, "topicGroupsLook").visible, "a phone never reads all the mail for them")
            mock.deviceKind = "tablet"
            verify(named(page, "topicGroupsLook").visible, "a tablet, as a computer")
            mock.deviceKind = "computer"
            verify(named(page, "topicGroupsLook").visible)
            mock.deviceKind = ""
        }

        // One menu kept (as the Reader and the mailbox keep theirs): a topic given to
        // one message never shows ticked on the next, which has none or another (a
        // bug of 4 December 2026: a click on a `checkable` button broke the bound tick).
        function test_the_last_message_ticks_never_stay() {
            const menu = createTemporaryObject(menuComponent, root)
            mock.asked = []
            menu.openAt(anchor, "[[\"/m/1\"]]", "/m/1", "")
            shown(menu)
            mouseClick(named(menu.contentItem, "topicChoice:tax"))
            compare(mock.asked[0], ["tag", "[[\"/m/1\"]]", "tax"])
            tryCompare(menu, "opened", false)
            menu.openAt(anchor, "[[\"/m/2\"]]", "/m/2", "")
            shown(menu)
            verify(!named(menu.contentItem, "topicChoice:tax").checked, "the last message's topic stays ticked on a message with none")
            menu.close()
            tryCompare(menu, "opened", false)
            menu.openAt(anchor, "[[\"/m/3\"]]", "/m/3", "choir")
            shown(menu)
            verify(named(menu.contentItem, "topicChoice:choir").checked)
            verify(!named(menu.contentItem, "topicChoice:tax").checked, "two topics ticked on a message that has one")
        }

        // A click on the ticked topic takes it off (the owner's answer B81): it never gives it again.
        function test_the_ticked_topic_is_taken_off() {
            const menu = createTemporaryObject(menuComponent, root)
            mock.asked = []
            menu.openAt(anchor, "[[\"/m/4\"]]", "/m/4", "choir")
            shown(menu)
            mouseClick(named(menu.contentItem, "topicChoice:choir"))
            compare(mock.asked[0], ["tag", "[[\"/m/4\"]]", ""])
        }
    }
}

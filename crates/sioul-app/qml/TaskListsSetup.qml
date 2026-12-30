// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Tasks ⚙ ▸ Task lists: each list that takes tasks alone, as its server
// declares it, on the same rows and in the same card as Agenda ⚙'s agendas
// (AgendasSetup.qml, `lists`; decided 28 December 2026): whose it is, who
// sees it, what you may do, whether its tasks are in your plan, what it is
// for; renamed and removed in its card, Details…. "New task list…" makes one
// on an account you choose, under the name you type (never by Sioul alone).
// A calendar that takes events too stays in Agenda ⚙.

import QtQuick

AgendasSetup {
    objectName: "taskListsSetup"
    lists: true
}

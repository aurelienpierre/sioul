// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Qt's messages heard for the crash log (src/crash.rs; sioul-core's
// crashlog, docs/crash-log.md): each one handed to Rust, which clears it and
// keeps the last ones, then to the handler that was there before (Qt's own,
// which writes to the error output or logcat, or the Windows log file's,
// cpp/windowslog.cpp). Qt's fatal message is the error of the report: Qt
// ends the program right after the handlers return.
//
// Two kinds never reach the log: the window's own `console.log` lines
// (category "qml"), which may name what the page shows, and web pages'
// (category "js"). Nor do debug messages. What is left is Qt's own words
// and the QML engine's errors, with their file and line.

#include <QByteArray>
#include <QtCore/qlogging.h>
#include <QString>
#include <QtGlobal>

#include <cstddef>
#include <cstring>

// Rust's side (src/crash.rs): the level as QtMsgType, the category and the
// words, as C strings that live through the call.
extern "C" void sioul_crash_qt(int level, const char *category, const char *text);
// The words cleared of what could be the person's, for the system's own log.
extern "C" void sioul_log_clear(const char *text, char *out, size_t room);

namespace {

QtMessageHandler before = nullptr;

// Whether a message may reach the log: Qt's own and the engine's, at the info level or above.
bool kept(QtMsgType type, const char *category)
{
    if (type == QtDebugMsg)
        return false;
    return std::strcmp(category, "qml") != 0 && std::strcmp(category, "js") != 0;
}

void heard(QtMsgType type, const QMessageLogContext &context, const QString &message)
{
    const char *category = context.category ? context.category : "default";
    if (kept(type, category)) {
        const QByteArray words = message.toUtf8();
        sioul_crash_qt(static_cast<int>(type), category, words.constData());
    }
    if (!before)
        return;
    // The window's checks (SIOUL_GRAB…) read their own lines, on made-up people.
    static const bool checked = qEnvironmentVariableIsSet("SIOUL_GRAB") || qEnvironmentVariableIsSet("SIOUL_GRAB_STEPS") || qEnvironmentVariableIsSet("SIOUL_GRAB_PHONE");
    if (checked) {
        before(type, context, message);
        return;
    }
    QByteArray cleared(8192, '\0');
    sioul_log_clear(message.toUtf8().constData(), cleared.data(), static_cast<size_t>(cleared.size()));
    // A web page's line says the page's address as its file: left out.
    const bool page = std::strcmp(category, "js") == 0;
    const QMessageLogContext place(page ? nullptr : context.file, page ? 0 : context.line, page ? nullptr : context.function, context.category);
    before(type, place, QString::fromUtf8(cleared.constData()));
}

} // namespace

// The handler put in place, the one before kept to hand each message on
// (Qt gives back its own default when none was set). Once, at the start.
extern "C" void sioul_crash_follow_qt()
{
    if (!before)
        before = qInstallMessageHandler(heard);
}

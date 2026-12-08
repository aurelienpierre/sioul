// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// On Windows, the window's log file (lib.rs, `windows_log`). Sioul is a
// window program there: what it writes on its error output went nowhere
// unless it was started from a terminal with a redirection, and Qt sent its
// own messages to the debugger's channel alone. Here the C runtime's error
// output (which Qt writes to) and Windows' error handle (which Rust writes
// to) both go to the file, unbuffered, appended; Qt's messages are written
// there too (or to the error output a terminal redirected), with the graphics backend and adapter chosen at the window's
// start (`qt.scenegraph.general`, `qt.rhi.general`), unless the environment
// sets its own rules (QT_LOGGING_RULES).

#include <QByteArray>
#include <QLoggingCategory>
#include <QtCore/qlogging.h>
#include <QString>
#include <QtGlobal>
#include <cstdio>

#ifdef Q_OS_WIN
#include <io.h>
#include <windows.h>

namespace {
void toFile(QtMsgType type, const QMessageLogContext &context, const QString &message)
{
    const QByteArray line = qFormatLogMessage(type, context, message).toUtf8();
    std::fprintf(stderr, "%s\n", line.constData());
}
}
#endif

// `path`: the log file, UTF-16, ending with a zero; null when the error
// output was redirected already (`2> file`), which then stays as it is. Qt's
// messages go to the error output in both cases, QML's `qml:` lines among
// them (web pages' `js:` lines are filtered out below): Qt's own handler sends them to the debugger's channel alone in
// a program without a console (issue #5). True when done.
extern "C" bool sioul_log_to_file(const wchar_t *path)
{
#ifdef Q_OS_WIN
    if (path) {
        if (!_wfreopen(path, L"a", stderr))
            return false;
        std::setvbuf(stderr, nullptr, _IONBF, 0);
        SetStdHandle(STD_ERROR_HANDLE, reinterpret_cast<HANDLE>(_get_osfhandle(_fileno(stderr))));
    }
    qInstallMessageHandler(toFile);
    // Web pages' console lines (the `js` category: sign-in pages, captured sites) never reach the file.
    if (qEnvironmentVariableIsEmpty("QT_LOGGING_RULES"))
        QLoggingCategory::setFilterRules(QStringLiteral("qt.scenegraph.general=true\nqt.rhi.general=true\njs=false"));
    return true;
#else
    (void)path;
    return false;
#endif
}

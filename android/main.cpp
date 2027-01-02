// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Sioul on Android: Qt for Android loads this library and calls main(). The
// window is Rust's (crates/sioul-app/src/lib.rs). Here, what a desktop gives
// a program and Android does not: the folders, named the XDG way; the
// language; the system's certificates; a log for what Rust writes to stderr;
// the Java side Rust needs for the KeyStore and the DNS servers; the doses'
// alarms (package/src/com/aurelienpierre/sioul/DoseAlarms.java); the time
// running's notification (TimeNote.java); the alarm at waking
// (WakeAlarms.java); the events' reminders and new mail's notification
// (EventAlarms.java, MailNotes.java); the end of work's notice and the
// night's (DayNotes.java); the pauses' do-not-disturb (PauseMode.java); do-not-disturb
// on every device and the phone kept in step in the background (StepService.java,
// DndReceiver.java, DndContacts.java); other apps' notifications held until
// their time (AppNotes.java, in a process of its own); and your
// addresses offered in the share sheet (MailShortcuts.java), with what other
// apps share to Sioul (ShareActivity.java).
//
// Android may start Sioul for a dose's alarm, a button of the time running,
// or the alarm at waking, alone: DoseAlarms.java then loads this library
// without Qt's Java side, which only Qt's loader starts, when the window
// opens. So all they reach here (the start, the sync apps' broadcasts, the
// alarms, the tapped dose, the time running, the wakings) speaks to Java
// directly (JNI), never through Qt's (QJniObject).

#include <QByteArray>
#include <QDir>
#include <QGuiApplication>
#include <QJniEnvironment>
#include <QJniObject>
#include <QQuickWindow>
#include <QString>
#include <QtCore/qcoreapplication_platform.h>
#include <QtCore/private/qandroidextras_p.h>

#include <android/api-level.h>
#include <android/log.h>
#include <jni.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#include <algorithm>
#include <atomic>
#include <cstdint>
#include <mutex>
#include <vector>

extern "C" int sioul_app_run();
extern "C" bool sioul_android_init(void *vm, void *context);
extern "C" void sioul_android_account_chosen(const char *name, const char *kind);
// At a dose's alarm (crates/sioul-app/src/alarms.rs): JSON texts, given back
// to sioul_string_free.
extern "C" char *sioul_alarm_decide(const void *hours, const char *key);
extern "C" char *sioul_alarm_taken(const void *hours, const char *key);
// The phone's zone changed or its clock was set (crates/sioul-app/src/alarms.rs): the doses handed again.
extern "C" void sioul_dose_zone(const void *hours, const char *zone);
// A button of the time running (crates/sioul-app/src/timenote.rs): the note
// shown next, as JSON, also given back to sioul_string_free.
extern "C" char *sioul_time_action(const void *hours, const char *action);
// A button of the needs' card, or the alarm's « Je me lève » (crates/sioul-app/src/neednote.rs):
// the card shown next, as JSON, also given back to sioul_string_free.
extern "C" char *sioul_need_action(const void *hours, const char *action);
// A list card of the home screen (crates/sioul-app/src/listcard.rs): JSON asked and
// answered, also given back to sioul_string_free.
extern "C" char *sioul_list_card(const void *hours, const char *question);
// The alarm at waking's coming rings (crates/sioul-app/src/wake.rs), in the
// phone's zone, as JSON; also given back to sioul_string_free.
extern "C" char *sioul_wake_next(const void *hours, const char *zone, bool fetch);
extern "C" void sioul_string_free(char *text);
// What the hours keep, one handle per process (crates/sioul-app/src/hours.rs):
// made by SioulApp.java once, handed to each call below, given back with it.
extern "C" void *sioul_hours_new();
extern "C" void sioul_hours_free(void *hours);
// Something shared to Sioul, or the files copied for it (crates/sioul-app/src/outside.rs).
extern "C" void sioul_handed();
extern "C" void sioul_keyboard(bool attached);
extern "C" void sioul_keyboard_room(int points);
// A mail attachment saved where you chose, or not (crates/sioul-app/src/attachments.rs): JSON.
extern "C" void sioul_attachment_saved(const char *json);
extern "C" void sioul_sign_in_returned(const char *json);
// A site's screen asks for a login from the window's vault, or takes the one
// chosen there (crates/sioul-app/src/sitefill.rs): a verb and its JSON; the
// JSON answer, which may hold a password, given back to sioul_site_fill_free,
// which wipes it.
extern "C" char *sioul_site_fill(const char *verb, const char *json);
extern "C" void sioul_site_fill_free(char *text);
// At an event's reminder, and the coming ones in the phone's zone
// (crates/sioul-app/src/eventalarms.rs): JSON, given back to sioul_string_free.
extern "C" char *sioul_event_decide(const void *hours, const char *key);
extern "C" char *sioul_event_coming(const void *hours, const char *zone);
// Do-not-disturb on every device and the phone in the background
// (crates/sioul-app/src/steps.rs, everywhere.rs): a step of the background
// service, its process said, do-not-disturb applied in Sioul's own process;
// JSON answers given back to sioul_string_free.
extern "C" char *sioul_steps_step(const void *hours, const char *reason);
extern "C" void sioul_steps_in_service();
extern "C" void sioul_steps_passed();
extern "C" char *sioul_steps_note(const void *hours);
extern "C" char *sioul_dnd_apply(const void *hours);
extern "C" char *sioul_dnd_heard(const void *hours, const char *json);
extern "C" char *sioul_dnd_toggle(const void *hours);
extern "C" char *sioul_dnd_through(const void *hours, const char *json);
// Other apps' notifications (crates/sioul-app/src/appnotes.rs): one decided,
// and what is held worked out again; JSON, given back to sioul_string_free.
extern "C" char *sioul_appnotes_decide(const void *hours, const char *json);
extern "C" char *sioul_appnotes_review(const void *hours, const char *json);
// The channels of other apps Sioul makes silent itself (the same file): a
// verb and its JSON; JSON, given back to sioul_string_free.
extern "C" char *sioul_appnotes_channels(const char *verb, const char *json);
// What Sioul says in the phone's shade of what it holds (the same file): a
// verb and its JSON; JSON, given back to sioul_string_free.
extern "C" char *sioul_appnotes_shade(const char *verb, const char *json);
// Replies from your computers (crates/sioul-app/src/replies.rs): the
// listener's questions, a verb and its JSON; JSON, given back to sioul_string_free.
extern "C" char *sioul_replies_listener(const char *verb, const char *json);
// Your security key held against the phone (crates/sioul-app/src/nfc.rs): a key came.
extern "C" void sioul_key_came();
// The phone's sealing: "Stop for now" pressed on its notification (crates/sioul-app/src/phonestore.rs).
extern "C" void sioul_seal_stop();
// Java's door to Sioul's own files (crates/sioul-app/src/door.rs; Door.java):
// read whole (0, the bytes given back to sioul_android_bytes_free; 1 none;
// 2 not read), written whole.
extern "C" int sioul_android_read(const char *path, uint8_t **bytes, size_t *length);
extern "C" void sioul_android_bytes_free(uint8_t *bytes, size_t length);
extern "C" bool sioul_android_write(const char *path, const uint8_t *bytes, size_t length);
// A read alone for the USB diagnosis (UsbFiles.java, ?through=vault; door.rs, review 17
// R17-2): the keyring reached, nothing else of Sioul's start; the store opened per read.
extern "C" bool sioul_android_init_reader(void *vm, void *context);
extern "C" int sioul_android_read_alone(const char *path, uint8_t **bytes, size_t *length);
// What does not work and needs fixing, read the same way (crates/sioul-app/src/door.rs, docs/issues.md).
extern "C" int sioul_android_issues_alone(bool json, uint8_t **bytes, size_t *length);

namespace {

// Android throws away what a program writes to stdout and stderr: Rust's
// messages and panics go to logcat instead, line by line, tagged "sioul".
int logPipe[2];

void *forwardLines(void *)
{
    FILE *lines = fdopen(logPipe[0], "r");
    if (!lines)
        return nullptr;
    char line[2048];
    while (fgets(line, sizeof line, lines))
        __android_log_write(ANDROID_LOG_INFO, "sioul", line);
    // The pipe closed (the process ending): the stream goes with it.
    fclose(lines);
    return nullptr;
}

void sendOutputToLogcat()
{
    setvbuf(stdout, nullptr, _IOLBF, 0);
    setvbuf(stderr, nullptr, _IONBF, 0);
    if (pipe(logPipe) != 0)
        return;
    dup2(logPipe[1], STDOUT_FILENO);
    dup2(logPipe[1], STDERR_FILENO);
    pthread_t thread;
    if (pthread_create(&thread, nullptr, forwardLines, nullptr) == 0)
        pthread_detach(thread);
}

// A variable of the environment, set unless it is already.
void setDefault(const char *name, const QByteArray &value)
{
    if (qEnvironmentVariableIsEmpty(name))
        qputenv(name, value);
}

// The application's Context, as Qt has it: for the window's own questions.
QJniObject applicationContext()
{
    const QJniObject context = QNativeInterface::QAndroidApplication::context();
    if (!context.isValid())
        return {};
    return context.callObjectMethod("getApplicationContext", "()Landroid/content/Context;");
}

// Java, without Qt: the process's JavaVM, given when Java loads this library;
// the application's Context, given at the start; DoseAlarms.java and
// TimeNote.java, found when the library is loaded, by the app's class
// loader, which Rust's threads lack.
JavaVM *javaVm = nullptr;
std::atomic<jobject> appContext = nullptr;
jclass doseAlarms = nullptr;
jclass timeNote = nullptr;
jclass needNote = nullptr;
jclass wakeAlarms = nullptr;
jclass pauseMode = nullptr;
jclass mailShortcuts = nullptr;
jclass eventAlarms = nullptr;
jclass mailNotes = nullptr;
jclass dayNotes = nullptr;
jclass stepService = nullptr;
jclass appNotes = nullptr;
jclass securityKeyLink = nullptr;

// This thread's JNIEnv. A thread of Rust's is attached to Java the first time,
// and let go when it ends.
JNIEnv *jni()
{
    if (!javaVm)
        return nullptr;
    JNIEnv *env = nullptr;
    if (javaVm->GetEnv(reinterpret_cast<void **>(&env), JNI_VERSION_1_6) == JNI_OK)
        return env;
    static pthread_key_t attached;
    static const bool keyed = pthread_key_create(&attached, [](void *) { javaVm->DetachCurrentThread(); }) == 0;
    if (!keyed || javaVm->AttachCurrentThread(&env, nullptr) != JNI_OK)
        return nullptr;
    pthread_setspecific(attached, env);
    return env;
}

// Java's local references made meanwhile, freed with it: on a thread of
// Rust's, nothing else frees them.
struct LocalFrame
{
    JNIEnv *env;
    explicit LocalFrame(JNIEnv *env)
        : env(env)
    {
        env->PushLocalFrame(16);
    }
    ~LocalFrame() { env->PopLocalFrame(nullptr); }
};

// Whether Java threw: the exception then cleared, its class alone said in the
// log. Its message, which may hold an address or a file, never is: JNI's own
// way to print an exception writes it whole.
bool threw(JNIEnv *env)
{
    const jthrowable thrown = env->ExceptionOccurred();
    if (!thrown)
        return false;
    env->ExceptionClear();
    const jclass kind = env->GetObjectClass(thrown);
    const jclass classes = env->FindClass("java/lang/Class");
    const jmethodID getName = classes ? env->GetMethodID(classes, "getName", "()Ljava/lang/String;") : nullptr;
    const auto name = getName ? static_cast<jstring>(env->CallObjectMethod(kind, getName)) : nullptr;
    const char *words = name && !env->ExceptionCheck() ? env->GetStringUTFChars(name, nullptr) : nullptr;
    __android_log_write(ANDROID_LOG_WARN, "sioul", words ? words : "a Java exception");
    if (words)
        env->ReleaseStringUTFChars(name, words);
    env->ExceptionClear();
    for (const jobject one : { static_cast<jobject>(name), static_cast<jobject>(classes), static_cast<jobject>(kind), static_cast<jobject>(thrown) })
        env->DeleteLocalRef(one);
    return true;
}

// Texts to and from Java as UTF-16: what JNI calls UTF-8 is not quite it.
jstring javaText(JNIEnv *env, const char *text)
{
    const QString utf16 = QString::fromUtf8(text);
    return env->NewString(reinterpret_cast<const jchar *>(utf16.utf16()), jsize(utf16.size()));
}

QByteArray utf8(JNIEnv *env, jstring text)
{
    if (!text)
        return {};
    const jchar *chars = env->GetStringChars(text, nullptr);
    if (!chars)
        return {};
    const QByteArray bytes = QString(reinterpret_cast<const QChar *>(chars), env->GetStringLength(text)).toUtf8();
    env->ReleaseStringChars(text, chars);
    return bytes;
}

// What a method of `object` without arguments answers, a text; "" when it fails.
QByteArray textOf(JNIEnv *env, jobject object, const char *method)
{
    if (!object)
        return {};
    const jmethodID id = env->GetMethodID(env->GetObjectClass(object), method, "()Ljava/lang/String;");
    if (threw(env) || !id)
        return {};
    const auto text = static_cast<jstring>(env->CallObjectMethod(object, id));
    return threw(env) ? QByteArray() : utf8(env, text);
}

// A static method of DoseAlarms.java; null when it is not there.
jmethodID doseMethod(JNIEnv *env, const char *name, const char *signature)
{
    if (!doseAlarms)
        return nullptr;
    const jmethodID id = env->GetStaticMethodID(doseAlarms, name, signature);
    return threw(env) ? nullptr : id;
}

// A static method of TimeNote.java; null when it is not there.
jmethodID timeMethod(JNIEnv *env, const char *name, const char *signature)
{
    if (!timeNote)
        return nullptr;
    const jmethodID id = env->GetStaticMethodID(timeNote, name, signature);
    return threw(env) ? nullptr : id;
}

// A static method of NeedNote.java; null when it is not there.
jmethodID needMethod(JNIEnv *env, const char *name, const char *signature)
{
    if (!needNote)
        return nullptr;
    const jmethodID id = env->GetStaticMethodID(needNote, name, signature);
    return threw(env) ? nullptr : id;
}

// A static method of WakeAlarms.java; null when it is not there.
jmethodID wakeMethod(JNIEnv *env, const char *name, const char *signature)
{
    if (!wakeAlarms)
        return nullptr;
    const jmethodID id = env->GetStaticMethodID(wakeAlarms, name, signature);
    return threw(env) ? nullptr : id;
}

// One of the app's classes, kept for Rust's threads; null when it is not there.
jclass appClass(JNIEnv *env, const char *name)
{
    const jclass found = env->FindClass(name);
    if (threw(env) || !found)
        return nullptr;
    const auto kept = static_cast<jclass>(env->NewGlobalRef(found));
    env->DeleteLocalRef(found);
    return kept;
}

// Sioul's folders, the XDG way, in the app's private storage, which no other
// app reads: configuration, data and state among its files, the cache where
// Android may empty it.
void setFolders(JNIEnv *env, jobject context)
{
    const auto folder = [env, context](const char *method) {
        const jmethodID id = env->GetMethodID(env->GetObjectClass(context), method, "()Ljava/io/File;");
        if (threw(env) || !id)
            return QByteArray();
        const jobject file = env->CallObjectMethod(context, id);
        return threw(env) ? QByteArray() : textOf(env, file, "getAbsolutePath");
    };
    const QByteArray files = folder("getFilesDir");
    const QByteArray cache = folder("getCacheDir");
    if (files.isEmpty())
        return;
    setDefault("HOME", files);
    setDefault("XDG_CONFIG_HOME", files + "/config");
    setDefault("XDG_DATA_HOME", files + "/data");
    setDefault("XDG_STATE_HOME", files + "/state");
    if (!cache.isEmpty())
        setDefault("XDG_CACHE_HOME", cache);
}

// The phone's language, from Java's Locale ("fr-FR"), where Sioul reads it on Linux.
void setLanguage(JNIEnv *env)
{
    const jclass locales = env->FindClass("java/util/Locale");
    const jmethodID current = locales ? env->GetStaticMethodID(locales, "getDefault", "()Ljava/util/Locale;") : nullptr;
    if (threw(env) || !current)
        return;
    const jobject locale = env->CallStaticObjectMethod(locales, current);
    if (threw(env))
        return;
    QByteArray tag = textOf(env, locale, "toLanguageTag");
    if (!tag.isEmpty())
        setDefault("LANG", tag.replace('-', '_') + ".UTF-8");
}

// The system's certificates for TLS, read through SSL_CERT_DIR: those Android
// keeps up to date (its Conscrypt module, Android 14 and later), else the
// system image's.
void setCertificates()
{
    for (const char *dir : { "/apex/com.android.conscrypt/cacerts", "/system/etc/security/cacerts" }) {
        if (QDir(QString::fromLatin1(dir)).exists()) {
            setDefault("SSL_CERT_DIR", dir);
            return;
        }
    }
}

// The start, once per process: by main() when Sioul opens, or first by
// DoseAlarms.java when Android starts Sioul for a dose's alarm alone.
void initialize(JNIEnv *env, jobject context)
{
    static std::once_flag once;
    std::call_once(once, [env, context] {
        sendOutputToLogcat();
        if (env) {
            const LocalFrame frame(env);
            if (context) {
                setFolders(env, context);
                // Lent to Rust for good: a global reference, never released.
                const jobject kept = env->NewGlobalRef(context);
                appContext.store(kept);
                sioul_android_init(javaVm, kept);
            }
            setLanguage(env);
        }
        if (!env || !context)
            __android_log_write(ANDROID_LOG_ERROR, "sioul", "No Android Context: no keyring, no DNS servers for sender checks, no doses' alarms.");
        setCertificates();
    });
}

// Sioul's notifications allowed: the doses whose reminder Android refused ring
// now (DoseAlarms.java). Any thread.
void dosesAllowed()
{
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context)
        return;
    const LocalFrame frame(env);
    if (const jmethodID allowed = doseMethod(env, "allowed", "(Landroid/content/Context;)V")) {
        env->CallStaticVoidMethod(doseAlarms, allowed, context);
        threw(env);
    }
}

// From Android 13, reminders need your yes: asked once a run, the first time
// doses are given while Sioul is on the screen, never as it is put away.
// Qt's question, which needs Qt's Java side: there only with the window.
void askNotifications()
{
    static std::atomic<bool> asked = false;
    if (android_get_device_api_level() < 33 || !QtAndroidPrivate::javaVM() || !qGuiApp
        || QGuiApplication::applicationState() != Qt::ApplicationActive)
        return;
    const QString permission = QStringLiteral("android.permission.POST_NOTIFICATIONS");
    if (QtAndroidPrivate::checkPermission(permission).result() == QtAndroidPrivate::Authorized || asked.exchange(true))
        return;
    QtAndroidPrivate::requestPermission(permission).then([](QtAndroidPrivate::PermissionResult result) {
        if (result == QtAndroidPrivate::Authorized)
            dosesAllowed();
    });
}

// What Rust answers at a dose's alarm, as a Java text.
jstring answered(JNIEnv *env, char *answer)
{
    const jstring text = answer ? javaText(env, answer) : nullptr;
    sioul_string_free(answer);
    return text;
}

} // namespace

// Android calls a library's JNI_OnLoad when Java loads it; for one without,
// the first it finds among the libraries it needs: Qt Multimedia's, which
// needs Qt's Java side started. This one keeps what the doses' alarms need,
// and starts nothing of Qt's: Qt's loader does, if the window opens.
extern "C" JNIEXPORT jint JNI_OnLoad(JavaVM *vm, void *)
{
    javaVm = vm;
    JNIEnv *env = nullptr;
    if (vm->GetEnv(reinterpret_cast<void **>(&env), JNI_VERSION_1_6) != JNI_OK)
        return JNI_ERR;
    if (!doseAlarms)
        doseAlarms = appClass(env, "com/aurelienpierre/sioul/DoseAlarms");
    if (!timeNote)
        timeNote = appClass(env, "com/aurelienpierre/sioul/TimeNote");
    if (!needNote)
        needNote = appClass(env, "com/aurelienpierre/sioul/NeedNote");
    if (!wakeAlarms)
        wakeAlarms = appClass(env, "com/aurelienpierre/sioul/WakeAlarms");
    if (!pauseMode)
        pauseMode = appClass(env, "com/aurelienpierre/sioul/PauseMode");
    if (!mailShortcuts)
        mailShortcuts = appClass(env, "com/aurelienpierre/sioul/MailShortcuts");
    if (!eventAlarms)
        eventAlarms = appClass(env, "com/aurelienpierre/sioul/EventAlarms");
    if (!mailNotes)
        mailNotes = appClass(env, "com/aurelienpierre/sioul/MailNotes");
    if (!dayNotes)
        dayNotes = appClass(env, "com/aurelienpierre/sioul/DayNotes");
    if (!stepService)
        stepService = appClass(env, "com/aurelienpierre/sioul/StepService");
    if (!appNotes)
        appNotes = appClass(env, "com/aurelienpierre/sioul/AppNotes");
    if (!securityKeyLink)
        securityKeyLink = appClass(env, "com/aurelienpierre/sioul/SecurityKeyLink");
    return JNI_VERSION_1_6;
}

// Android's own chooser of the phone's accounts (Murena, Google, another
// address): the one you pick, by its name (an address, usually) and its kind,
// goes back to Rust (crates/sioul-app/src/backend.rs). Android lends no
// password: Sioul finds the servers and asks it once, as on a computer.
extern "C" void sioul_android_choose_account()
{
    const QJniObject intent = QJniObject::callStaticObjectMethod(
        "android/accounts/AccountManager", "newChooseAccountIntent",
        "(Landroid/accounts/Account;Ljava/util/List;[Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Landroid/os/Bundle;)Landroid/content/Intent;",
        nullptr, nullptr, nullptr, nullptr, nullptr, nullptr, nullptr);
    if (!intent.isValid()) {
        sioul_android_account_chosen("", "");
        return;
    }
    QtAndroidPrivate::startActivity(intent, 4242, [](int, int result, const QJniObject &data) {
        // Activity.RESULT_OK is -1; AccountManager.KEY_ACCOUNT_NAME, KEY_ACCOUNT_TYPE.
        if (result != -1 || !data.isValid()) {
            sioul_android_account_chosen("", "");
            return;
        }
        const auto extra = [&data](const char *key) {
            return data.callObjectMethod("getStringExtra", "(Ljava/lang/String;)Ljava/lang/String;", QJniObject::fromString(QString::fromLatin1(key)).object<jstring>()).toString().toUtf8();
        };
        const QByteArray name = extra("authAccount");
        const QByteArray kind = extra("accountType");
        sioul_android_account_chosen(name.constData(), kind.constData());
    });
}

// Whether Sioul may reach your files by their path, as the sharing folder
// your sync app carries is: "All files access" (Android 11 and later), else
// the storage permission of older versions.
extern "C" bool sioul_android_files_access()
{
    if (QNativeInterface::QAndroidApplication::sdkVersion() >= 30)
        return QJniObject::callStaticMethod<jboolean>("android/os/Environment", "isExternalStorageManager");
    return QtAndroidPrivate::checkPermission(QStringLiteral("android.permission.WRITE_EXTERNAL_STORAGE")).result() == QtAndroidPrivate::Authorized;
}

// Recents' picture of Sioul kept out while a health card is open (main.qml's
// RecentsGuard, crates/sioul-app/src/backend.rs): Android's overview of apps
// then shows Sioul's icon and name, not a medicine; on again once it closes.
// Android 13 and later only (Activity.setRecentsScreenshotEnabled): before,
// the only way is FLAG_SECURE, which would stop your own screenshots too, so
// nothing is done. On the window's activity, on Android's main thread.
extern "C" void sioul_android_recents_picture(bool shown)
{
    if (android_get_device_api_level() < 33)
        return;
    (void)QNativeInterface::QAndroidApplication::runOnAndroidMainThread([shown]() {
        const QJniObject activity = QNativeInterface::QAndroidApplication::context();
        QJniEnvironment env;
        const jclass kind = env.findClass("android/app/Activity");
        if (!activity.isValid() || !kind || !env->IsInstanceOf(activity.object(), kind))
            return;
        activity.callMethod<void>("setRecentsScreenshotEnabled", "(Z)V", jboolean(shown));
        env.checkAndClearExceptions();
    });
}

// Android's own switch for it: its settings page for Sioul, or the question.
extern "C" void sioul_android_ask_files_access()
{
    if (QNativeInterface::QAndroidApplication::sdkVersion() < 30) {
        QtAndroidPrivate::requestPermission(QStringLiteral("android.permission.WRITE_EXTERNAL_STORAGE"));
        return;
    }
    const QJniObject context = applicationContext();
    const QString package = context.callObjectMethod("getPackageName", "()Ljava/lang/String;").toString();
    const QJniObject uri = QJniObject::callStaticObjectMethod("android/net/Uri", "parse", "(Ljava/lang/String;)Landroid/net/Uri;",
                                                              QJniObject::fromString(QStringLiteral("package:") + package).object<jstring>());
    const QJniObject intent("android/content/Intent", "(Ljava/lang/String;Landroid/net/Uri;)V",
                            QJniObject::fromString(QStringLiteral("android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION")).object<jstring>(),
                            uri.object());
    QtAndroidPrivate::startActivity(intent, 4243, static_cast<QAndroidActivityResultReceiver *>(nullptr));
}

// A sync app asked to look for changes now rather than at its next round
// (Murena's eDrive looks every half hour): a broadcast to its receiver, by
// its package, its receiver's class and the action it waits for (the known
// sync apps are Rust's, crates/sioul-app/src/share.rs). What Sioul wrote goes
// up and what the other devices wrote comes down in seconds. Without that
// app, nothing happens. Also at a dose's alarm, without Qt.
extern "C" void sioul_android_broadcast(const char *package, const char *receiver, const char *action)
{
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context || !package || !receiver || !action)
        return;
    const LocalFrame frame(env);
    const jclass intents = env->FindClass("android/content/Intent");
    const jmethodID make = intents ? env->GetMethodID(intents, "<init>", "(Ljava/lang/String;)V") : nullptr;
    const jmethodID name = intents ? env->GetMethodID(intents, "setClassName", "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;") : nullptr;
    const jmethodID send = env->GetMethodID(env->GetObjectClass(context), "sendBroadcast", "(Landroid/content/Intent;)V");
    if (threw(env) || !make || !name || !send)
        return;
    const jobject intent = env->NewObject(intents, make, javaText(env, action));
    if (threw(env) || !intent)
        return;
    // Sioul's own receivers by the app's own package, whatever Rust names: a build
    // under another application id (a trial package beside the installed Sioul)
    // never reaches the other one's.
    jstring target = javaText(env, package);
    if (strcmp(package, "com.aurelienpierre.sioul") == 0) {
        const jmethodID own = env->GetMethodID(env->GetObjectClass(context), "getPackageName", "()Ljava/lang/String;");
        const auto ownName = own ? static_cast<jstring>(env->CallObjectMethod(context, own)) : nullptr;
        if (threw(env))
            return;
        if (ownName)
            target = ownName;
    }
    env->CallObjectMethod(intent, name, target, javaText(env, receiver));
    if (threw(env))
        return;
    env->CallVoidMethod(context, send, intent);
    threw(env);
}

// The doses of the next two days, given to Android's alarm clock in place of
// those given before (crates/sioul-app/src/alarms.rs): JSON [{key, at (Unix
// milliseconds), title}]. DoseAlarms.java keeps the list for Android's
// restarts. Any thread.
extern "C" void sioul_android_set_alarms(const char *json)
{
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context || !json)
        return;
    {
        const LocalFrame frame(env);
        const jmethodID set = doseMethod(env, "set", "(Landroid/content/Context;Ljava/lang/String;)V");
        if (!set)
            return;
        env->CallStaticVoidMethod(doseAlarms, set, context, javaText(env, json));
        threw(env);
    }
    if (strstr(json, "\"key\""))
        askNotifications();
}

// Whether the doses' alarms ring on time: Android's "Alarms & reminders"
// allowed (yours to take back on Android 12, given from 13). Without it they
// may come up to an hour late. Not known: false.
extern "C" bool sioul_android_exact_alarms()
{
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context)
        return false;
    const LocalFrame frame(env);
    const jmethodID exact = doseMethod(env, "exact", "(Landroid/content/Context;)Z");
    if (!exact)
        return false;
    const jboolean on = env->CallStaticBooleanMethod(doseAlarms, exact, context);
    return !threw(env) && on;
}

// Whether a reminder can show at all: Sioul's notifications on (from Android
// 13, your yes) and its "Doses" channel not turned off. Not known: true, so that
// a dose's reminder is tried rather than held back.
extern "C" bool sioul_android_notifications_allowed()
{
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context)
        return true;
    const LocalFrame frame(env);
    const jmethodID allowed = doseMethod(env, "notificationsAllowed", "(Landroid/content/Context;)Z");
    if (!allowed)
        return true;
    const jboolean on = env->CallStaticBooleanMethod(doseAlarms, allowed, context);
    return threw(env) || on;
}

// A dose marked, here or on another device: its reminder, if one shows, goes,
// so that none says due what was taken. Any thread.
extern "C" void sioul_android_remove_reminder(const char *key)
{
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context || !key)
        return;
    const LocalFrame frame(env);
    if (const jmethodID dismiss = doseMethod(env, "dismiss", "(Landroid/content/Context;Ljava/lang/String;)V")) {
        env->CallStaticVoidMethod(doseAlarms, dismiss, context, javaText(env, key));
        threw(env);
    }
}

// The dose of a tapped reminder, once (kept by DoseOpener.java): copied into
// `key`, `size` bytes with the closing zero. False, and "", when there is none.
extern "C" bool sioul_android_take_opened(char *key, int size)
{
    if (!key || size <= 0)
        return false;
    key[0] = '\0';
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context)
        return false;
    const LocalFrame frame(env);
    const jmethodID take = doseMethod(env, "takeOpened", "(Landroid/content/Context;)Ljava/lang/String;");
    if (!take)
        return false;
    const auto text = static_cast<jstring>(env->CallStaticObjectMethod(doseAlarms, take, context));
    if (threw(env))
        return false;
    const QByteArray opened = utf8(env, text);
    if (opened.isEmpty())
        return false;
    if (opened.size() >= size) {
        __android_log_print(ANDROID_LOG_ERROR, "sioul", "A tapped dose's key is longer than %d bytes.", size - 1);
        return false;
    }
    memcpy(key, opened.constData(), size_t(opened.size()) + 1);
    return true;
}

// The time running, in Android's notifications while a focus session runs
// (crates/sioul-app/src/timenote.rs): JSON as TimeNote.java reads it, put up
// or changed; "" takes it away. Its first showing asks for notifications
// from Android 13, as the doses do. Any thread.
extern "C" void sioul_android_time_note(const char *json)
{
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context || !json)
        return;
    {
        const LocalFrame frame(env);
        const jmethodID show = timeMethod(env, "show", "(Landroid/content/Context;Ljava/lang/String;)V");
        if (!show)
            return;
        env->CallStaticVoidMethod(timeNote, show, context, javaText(env, json));
        threw(env);
    }
    if (*json)
        askNotifications();
}

// The alarm at waking's coming rings (crates/sioul-app/src/wake.rs): JSON
// {rings, looks, week, zone, words}, kept by WakeAlarms.java, which gives the
// next to Android's alarm clock. The first list that rings asks for
// notifications from Android 13, as the doses do: the ring shows its Stop in
// one. Any thread.
extern "C" void sioul_android_set_wake(const char *json)
{
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context || !json)
        return;
    {
        const LocalFrame frame(env);
        const jmethodID set = wakeMethod(env, "set", "(Landroid/content/Context;Ljava/lang/String;)V");
        if (!set)
            return;
        env->CallStaticVoidMethod(wakeAlarms, set, context, javaText(env, json));
        threw(env);
    }
    const char *rings = strstr(json, "\"rings\":[");
    if (rings && rings[9] >= '0' && rings[9] <= '9')
        askNotifications();
}

// What Android allows the alarm at waking: 1 exact alarms ("Alarms &
// reminders"), 2 the screen lit over the lock screen (refusable from Android
// 14), 4 notifications. Not known: 0.
extern "C" int sioul_android_wake_state()
{
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context)
        return 0;
    const LocalFrame frame(env);
    const jmethodID state = wakeMethod(env, "state", "(Landroid/content/Context;)I");
    if (!state)
        return 0;
    const jint bits = env->CallStaticIntMethod(wakeAlarms, state, context);
    return threw(env) ? 0 : int(bits);
}

// "Try the alarm" (crates/sioul-app/src/wake.rs): JSON {at (Unix ms), words},
// rung by WakeAlarms.java as a waking is, the next waking left as it is.
// Its answer: 0 it rings; 1 exact alarms refused, 2 notifications, 3 the full
// screen (nothing set); -1 not asked. Notifications refused: asked for (from
// Android 13), as for the doses. From the window.
extern "C" int sioul_android_wake_try(const char *json)
{
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context || !json)
        return -1;
    jint answer = -1;
    {
        const LocalFrame frame(env);
        const jmethodID tried = wakeMethod(env, "tryNow", "(Landroid/content/Context;Ljava/lang/String;)I");
        if (!tried)
            return -1;
        answer = env->CallStaticIntMethod(wakeAlarms, tried, context, javaText(env, json));
        if (threw(env))
            return -1;
    }
    if (answer == 2)
        askNotifications();
    return int(answer);
}

// Android's own page where the alarm at waking is allowed: "exact",
// "screen", "notifications". From the window.
extern "C" void sioul_android_wake_settings(const char *which)
{
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context || !which)
        return;
    const LocalFrame frame(env);
    if (const jmethodID settings = wakeMethod(env, "settings", "(Landroid/content/Context;Ljava/lang/String;)V")) {
        env->CallStaticVoidMethod(wakeAlarms, settings, context, javaText(env, which));
        threw(env);
    }
}

// The pauses' do-not-disturb (crates/sioul-app/src/dnd.rs, PauseMode.java):
// a verb ("can", "enter", "leave", "pressed", "open") and its JSON, Java's
// answer in JSON, given back to sioul_android_dnd_free; null when Java gave
// none. Any thread.
extern "C" char *sioul_android_dnd(const char *verb, const char *json)
{
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context || !verb || !json || !pauseMode)
        return nullptr;
    const LocalFrame frame(env);
    const jmethodID call = env->GetStaticMethodID(pauseMode, "call", "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;");
    if (threw(env) || !call)
        return nullptr;
    const auto answer = static_cast<jstring>(env->CallStaticObjectMethod(pauseMode, call, context, javaText(env, verb), javaText(env, json)));
    if (threw(env) || !answer)
        return nullptr;
    return strdup(utf8(env, answer).constData());
}

extern "C" void sioul_android_dnd_free(char *text)
{
    free(text);
}

// Your addresses that can send, offered in the share sheet and at a long
// press on Sioul's icon (crates/sioul-app/src/outside.rs, MailShortcuts.java):
// JSON {accounts: [{id, short, long}], gone}, the most used first; given when
// it changes, while the window is shown. Any thread.
extern "C" void sioul_android_mail_shortcuts(const char *json)
{
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context || !json || !mailShortcuts)
        return;
    const LocalFrame frame(env);
    const jmethodID set = env->GetStaticMethodID(mailShortcuts, "set", "(Landroid/content/Context;Ljava/lang/String;)V");
    if (threw(env) || !set)
        return;
    env->CallStaticVoidMethod(mailShortcuts, set, context, javaText(env, json));
    threw(env);
}

// Your security key held against the phone or plugged into its USB-C port
// (crates/sioul-app/src/nfc.rs, SecurityKeyLink.java, Ccid.java). Any thread, Rust's own included. Never a byte of an
// APDU written anywhere: a command's copy here is wiped once sent (Java wipes
// its own), an answer's once copied, and the copy Rust is given is wiped
// when it gives it back.

// SecurityKeyLink's static method `name`; null when it is not there.
jmethodID keyMethod(JNIEnv *env, const char *name, const char *signature)
{
    if (!securityKeyLink)
        return nullptr;
    const jmethodID id = env->GetStaticMethodID(securityKeyLink, name, signature);
    return threw(env) ? nullptr : id;
}

// NFC: 0 none in this phone, 1 switched off, 2 ready.
extern "C" int sioul_android_key_state()
{
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context)
        return 0;
    const LocalFrame frame(env);
    const jmethodID state = keyMethod(env, "state", "(Landroid/content/Context;)I");
    if (!state)
        return 0;
    const jint answer = env->CallStaticIntMethod(securityKeyLink, state, context);
    return threw(env) ? 0 : int(answer);
}

// A key wanted now (1), or no longer (0): reader mode on the window's
// activity, which Qt gives; nothing without the window.
extern "C" void sioul_android_key_want(int wanted)
{
    JNIEnv *env = jni();
    if (!env)
        return;
    const LocalFrame frame(env);
    const QJniObject activity = QNativeInterface::QAndroidApplication::context();
    const jmethodID want = keyMethod(env, "want", "(Landroid/content/Context;Z)V");
    if (!activity.isValid() || !want)
        return;
    env->CallStaticVoidMethod(securityKeyLink, want, activity.object(), wanted ? JNI_TRUE : JNI_FALSE);
    threw(env);
}

// Whether this phone takes a key plugged into its USB-C port: 1 or 0.
extern "C" int sioul_android_key_usb()
{
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context)
        return 0;
    const LocalFrame frame(env);
    const jmethodID usb = keyMethod(env, "usbHost", "(Landroid/content/Context;)Z");
    if (!usb)
        return 0;
    const jboolean answer = env->CallStaticBooleanMethod(securityKeyLink, usb, context);
    return threw(env) ? 0 : (answer ? 1 : 0);
}

// The key in reach now: 0 none; 1 a key, its longest exchange, whether it
// takes extended length (1) and whether it is plugged in (1) or held (0);
// 2 a key plugged in that Android refused Sioul; 3 one another app holds.
extern "C" int sioul_android_key_held(int *max, int *extended, int *plugged)
{
    JNIEnv *env = jni();
    if (!env || !max || !extended || !plugged)
        return 0;
    const LocalFrame frame(env);
    const jmethodID held = keyMethod(env, "held", "()[I");
    if (!held)
        return 0;
    const auto answer = static_cast<jintArray>(env->CallStaticObjectMethod(securityKeyLink, held));
    if (threw(env) || !answer || env->GetArrayLength(answer) < 4)
        return 0;
    jint values[4] = { 0, 0, 0, 0 };
    env->GetIntArrayRegion(answer, 0, 4, values);
    if (threw(env))
        return 0;
    *max = values[1];
    *extended = values[2];
    *plugged = values[3];
    return values[0];
}

// One APDU to the key held: 0 and its answer (malloc'd, for
// sioul_android_key_free); 1 the key left the field; 2 another failure.
// The exception is cleared here, never described: nothing reaches the log.
extern "C" int sioul_android_key_transceive(const uint8_t *command, size_t length, uint8_t **answer, size_t *answerLength)
{
    JNIEnv *env = jni();
    if (!env || !command || !answer || !answerLength || length > 65544)
        return 2;
    const LocalFrame frame(env);
    const jmethodID transceive = keyMethod(env, "transceive", "([B)[B");
    if (!transceive)
        return 2;
    const jsize size = jsize(length);
    const jbyteArray sent = env->NewByteArray(size);
    if (!sent || env->ExceptionCheck()) {
        env->ExceptionClear();
        return 2;
    }
    env->SetByteArrayRegion(sent, 0, size, reinterpret_cast<const jbyte *>(command));
    const auto got = static_cast<jbyteArray>(env->CallStaticObjectMethod(securityKeyLink, transceive, sent));
    const std::vector<jbyte> blank(length, 0);
    if (env->ExceptionCheck()) {
        const jthrowable thrown = env->ExceptionOccurred();
        env->ExceptionClear();
        env->SetByteArrayRegion(sent, 0, size, blank.data());
        const jclass lost = env->FindClass("android/nfc/TagLostException");
        const bool gone = lost && thrown && env->IsInstanceOf(thrown, lost);
        env->ExceptionClear();
        return gone ? 1 : 2;
    }
    env->SetByteArrayRegion(sent, 0, size, blank.data());
    if (!got)
        return 2;
    const jsize got_size = env->GetArrayLength(got);
    auto *copy = static_cast<uint8_t *>(malloc(size_t(got_size > 0 ? got_size : 1)));
    if (!copy)
        return 2;
    env->GetByteArrayRegion(got, 0, got_size, reinterpret_cast<jbyte *>(copy));
    const std::vector<jbyte> wiped(size_t(got_size), 0);
    env->SetByteArrayRegion(got, 0, got_size, wiped.data());
    env->ExceptionClear();
    *answer = copy;
    *answerLength = size_t(got_size);
    return 0;
}

// An answer of sioul_android_key_transceive, wiped, then freed.
extern "C" void sioul_android_key_free(uint8_t *answer, size_t length)
{
    if (!answer)
        return;
    volatile uint8_t *bytes = answer;
    for (size_t i = 0; i < length; ++i)
        bytes[i] = 0;
    free(answer);
}

// "Open NFC settings".
extern "C" void sioul_android_key_settings()
{
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context)
        return;
    const LocalFrame frame(env);
    if (const jmethodID settings = keyMethod(env, "settings", "(Landroid/content/Context;)V")) {
        env->CallStaticVoidMethod(securityKeyLink, settings, context);
        threw(env);
    }
}

// SecurityKeyLink.java's side: a key came, on NFC's thread.
extern "C" JNIEXPORT void JNICALL Java_com_aurelienpierre_sioul_SecurityKeyLink_nativeHeld(JNIEnv *, jclass)
{
    sioul_key_came();
}

// SealService.java's side: "Stop for now" pressed on the sealing's
// notification; Rust stops the sealing between two of its turns. In Sioul's
// own process, where the sealing runs and this library is loaded.
extern "C" JNIEXPORT void JNICALL Java_com_aurelienpierre_sioul_SealService_nativeStop(JNIEnv *, jclass)
{
    sioul_seal_stop();
}

// ShareActivity.java's side: a request written in Sioul's drafts folder, or
// the files copied for one; Rust takes it now if the window runs, else as it
// comes up. From a thread of Java's, Qt's loader having loaded this library.
extern "C" JNIEXPORT void JNICALL Java_com_aurelienpierre_sioul_ShareActivity_nativeHanded(JNIEnv *, jclass)
{
    sioul_handed();
}

// StepService.java's side: the configuration changed, a hardware keyboard
// attached or not then (devicekind.rs keeps it, the status line shows the
// keys while one is). On Android's main thread.
extern "C" JNIEXPORT void JNICALL Java_com_aurelienpierre_sioul_StepService_nativeKeyboard(JNIEnv *, jclass, jboolean attached)
{
    sioul_keyboard(attached == JNI_TRUE);
}

// KeyboardRoom.java's side: the room the on-screen keyboard takes at the
// window's bottom, in Qt's points, 0 when it is down (devicekind.rs; main.qml
// leaves it). On Android's main thread.
extern "C" JNIEXPORT void JNICALL Java_com_aurelienpierre_sioul_KeyboardRoom_nativeRoom(JNIEnv *, jclass, jint points)
{
    sioul_keyboard_room(points);
}

// AttachmentSave.java's side: a mail attachment copied where Android's
// question answered, or not ({path, name, saved, shown} or {…, problem});
// Rust says it in the status line. From a thread of Java's, while Sioul's
// window runs (Java catches the link error otherwise).
extern "C" JNIEXPORT void JNICALL Java_com_aurelienpierre_sioul_AttachmentSave_nativeSaved(JNIEnv *env, jclass, jstring json)
{
    sioul_attachment_saved(utf8(env, json).constData());
}

// SignIn.java's side: an extension's sign-in page answered, {returned} or
// {cancelled}; Rust gives it to the extension waiting (extensions.rs). On
// Android's main thread, while Sioul's window runs (Java catches the link
// error otherwise).
extern "C" JNIEXPORT void JNICALL Java_com_aurelienpierre_sioul_SignIn_nativeReturned(JNIEnv *env, jclass, jstring json)
{
    sioul_sign_in_returned(utf8(env, json).constData());
}

// SiteScreen.java's side: a site's screen asks for a login from the window's
// vault ("ask" {url, mode}) or takes the one chosen in the window ("take"
// {url}), on a thread of Java's, once DoseAlarms loaded Sioul's library
// (sitefill.rs). The answer may hold the call that fills the page, with its
// password: never logged here; its UTF-8 copy is wiped as it is given back,
// and its UTF-16 copy once Java holds its own.
extern "C" JNIEXPORT jstring JNICALL Java_com_aurelienpierre_sioul_SiteScreen_nativeFill(JNIEnv *env, jclass, jstring verb, jstring json)
{
    char *answer = sioul_site_fill(utf8(env, verb).constData(), utf8(env, json).constData());
    if (!answer)
        return nullptr;
    QString utf16 = QString::fromUtf8(answer);
    sioul_site_fill_free(answer);
    const jstring text = env->NewString(reinterpret_cast<const jchar *>(utf16.utf16()), jsize(utf16.size()));
    utf16.fill(QChar(u'\0'));
    return text;
}

// Sioul away (in the back, the screen off): what the window draws with (its
// scene graph and graphics, about 90 MB on a phone) given back to Android,
// made again when Sioul comes back. Qt keeps it by default; here it lets go
// when the window is no longer shown and `releaseResources` is asked
// (main.qml, as Sioul goes away). Once the window is made, on its thread.
extern "C" void sioul_android_lean_window()
{
    for (QWindow *window : QGuiApplication::topLevelWindows()) {
        if (auto *quick = qobject_cast<QQuickWindow *>(window)) {
            quick->setPersistentGraphics(false);
            quick->setPersistentSceneGraph(false);
        }
    }
}

// The hours' handle of this process (SioulApp.java): made once, kept by
// Java, handed back to each call that reads the hours; never kept here.
static const void *handle(jlong hours)
{
    return reinterpret_cast<const void *>(static_cast<intptr_t>(hours));
}

extern "C" JNIEXPORT jlong JNICALL Java_com_aurelienpierre_sioul_SioulApp_nativeHoursNew(JNIEnv *, jclass)
{
    return static_cast<jlong>(reinterpret_cast<intptr_t>(sioul_hours_new()));
}

extern "C" JNIEXPORT void JNICALL Java_com_aurelienpierre_sioul_SioulApp_nativeHoursFree(JNIEnv *, jclass, jlong hours)
{
    sioul_hours_free(reinterpret_cast<void *>(static_cast<intptr_t>(hours)));
}

// DoseAlarms.java's side here: Sioul started without its window, then Rust's
// answers at a dose's alarm, on a thread of Java's (each may take half a
// minute: never Android's main thread).
extern "C" JNIEXPORT void JNICALL Java_com_aurelienpierre_sioul_DoseAlarms_nativeInit(JNIEnv *env, jclass, jobject context)
{
    initialize(env, context);
}

extern "C" JNIEXPORT jstring JNICALL Java_com_aurelienpierre_sioul_DoseAlarms_nativeDecide(JNIEnv *env, jclass, jlong hours, jstring key)
{
    return answered(env, sioul_alarm_decide(handle(hours), utf8(env, key).constData()));
}

extern "C" JNIEXPORT jstring JNICALL Java_com_aurelienpierre_sioul_DoseAlarms_nativeTaken(JNIEnv *env, jclass, jlong hours, jstring key)
{
    return answered(env, sioul_alarm_taken(handle(hours), utf8(env, key).constData()));
}

extern "C" JNIEXPORT void JNICALL Java_com_aurelienpierre_sioul_DoseAlarms_nativeZone(JNIEnv *env, jclass, jlong hours, jstring zone)
{
    sioul_dose_zone(handle(hours), utf8(env, zone).constData());
}

// The needs' card in Android's notifications (crates/sioul-app/src/neednote.rs):
// JSON as NeedNote.java reads it, put up or changed; "" takes it away. Whether a
// card shows now (posted on a channel and with notifications that show it): when
// not, Rust posts the block's notice at its time as before (review 92 R92-12). Any thread.
extern "C" bool sioul_android_need_note(const char *json)
{
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context || !json)
        return false;
    const LocalFrame frame(env);
    const jmethodID show = needMethod(env, "show", "(Landroid/content/Context;Ljava/lang/String;)Z");
    if (!show)
        return false;
    const jboolean shown = env->CallStaticBooleanMethod(needNote, show, context, javaText(env, json));
    if (threw(env))
        return false;
    return shown == JNI_TRUE;
}

// NeedReceiver.java's side: a button of the needs' card, or the alarm's « Je me lève »,
// after DoseAlarms loaded and started Sioul's library; on a thread of Java's (it waits
// for the sharing: never Android's main thread).
extern "C" JNIEXPORT jstring JNICALL Java_com_aurelienpierre_sioul_NeedNote_nativeAction(JNIEnv *env, jclass, jlong hours, jstring action)
{
    return answered(env, sioul_need_action(handle(hours), utf8(env, action).constData()));
}

// HomeCardList.java's side: a box ticked on a list card, what one shows, once
// DoseAlarms loaded and started Sioul's library; on a thread of Java's (files,
// and the sharing after a tick: never Android's main thread).
extern "C" JNIEXPORT jstring JNICALL Java_com_aurelienpierre_sioul_HomeCardList_nativeAsk(JNIEnv *env, jclass, jlong hours, jstring question)
{
    return answered(env, sioul_list_card(handle(hours), utf8(env, question).constData()));
}

// TimeReceiver.java's side: a button of the time running, after DoseAlarms
// loaded and started Sioul's library; on a thread of Java's (it waits for the
// sharing: never Android's main thread).
extern "C" JNIEXPORT jstring JNICALL Java_com_aurelienpierre_sioul_TimeNote_nativeAction(JNIEnv *env, jclass, jlong hours, jstring action)
{
    return answered(env, sioul_time_action(handle(hours), utf8(env, action).constData()));
}

// WakeAlarms.java's side: the alarm at waking's coming rings, asked at a
// ring, before one, after a restart or a change of time or zone, once
// DoseAlarms loaded and started Sioul's library; Rust reads what your other
// devices wrote first, on a thread of Java's (never Android's main thread).
extern "C" JNIEXPORT jstring JNICALL Java_com_aurelienpierre_sioul_WakeAlarms_nativeNext(JNIEnv *env, jclass, jlong hours, jstring zone, jboolean fetch)
{
    return answered(env, sioul_wake_next(handle(hours), utf8(env, zone).constData(), fetch == JNI_TRUE));
}

// Reminders before events (crates/sioul-app/src/eventalarms.rs,
// EventAlarms.java): the coming ones, as JSON {reminders, look, words}, given
// to Android's alarm clock in place of those given before; the first list
// that holds one asks for notifications from Android 13, as the doses do.
// Any thread.
extern "C" void sioul_android_set_event_alarms(const char *json)
{
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context || !json || !eventAlarms)
        return;
    {
        const LocalFrame frame(env);
        const jmethodID set = env->GetStaticMethodID(eventAlarms, "set", "(Landroid/content/Context;Ljava/lang/String;)V");
        if (threw(env) || !set)
            return;
        env->CallStaticVoidMethod(eventAlarms, set, context, javaText(env, json));
        threw(env);
    }
    if (strstr(json, "\"key\""))
        askNotifications();
}

// An event's reminder shown, "Events" (EventAlarms.show): from the window's
// minute, or from Rust's answer at its alarm. Any thread.
extern "C" void sioul_android_event_note(const char *json)
{
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context || !json || !eventAlarms)
        return;
    const LocalFrame frame(env);
    const jmethodID show = env->GetStaticMethodID(eventAlarms, "show", "(Landroid/content/Context;Ljava/lang/String;)V");
    if (threw(env) || !show)
        return;
    env->CallStaticVoidMethod(eventAlarms, show, context, javaText(env, json));
    threw(env);
}

// New mail at the times it may come, "New mail" (crates/sioul-app/src/
// mailnote.rs, MailNotes.java): from the window's process, or from the one
// that fetches mail while Sioul is away. The first, shown while Sioul is on
// the screen, asks for notifications from Android 13, as the doses do. Any thread.
extern "C" void sioul_android_mail_note(const char *json)
{
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context || !json || !mailNotes)
        return;
    {
        const LocalFrame frame(env);
        const jmethodID show = env->GetStaticMethodID(mailNotes, "show", "(Landroid/content/Context;Ljava/lang/String;)V");
        if (threw(env) || !show)
            return;
        env->CallStaticVoidMethod(mailNotes, show, context, javaText(env, json));
        threw(env);
    }
    askNotifications();
}

// The end of work's notice or the night's, with their buttons, "End of the
// day" (crates/sioul-app/src/eventalarms.rs `day_note`, DayNotes.java): from
// Rust's answer at their alarm, in whichever process it rang. Any thread.
extern "C" void sioul_android_day_note(const char *json)
{
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context || !json || !dayNotes)
        return;
    const LocalFrame frame(env);
    const jmethodID show = env->GetStaticMethodID(dayNotes, "show", "(Landroid/content/Context;Ljava/lang/String;)V");
    if (threw(env) || !show)
        return;
    env->CallStaticVoidMethod(dayNotes, show, context, javaText(env, json));
    threw(env);
}

// What a tapped reminder or mail notification opens, once (kept by
// ReminderOpener.java), JSON {kind, key}: copied into `buffer`, `size` bytes
// with the closing zero. False, and "", when there is none.
extern "C" bool sioul_android_take_reminder_opened(char *buffer, int size)
{
    if (!buffer || size <= 0)
        return false;
    buffer[0] = '\0';
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context || !eventAlarms)
        return false;
    const LocalFrame frame(env);
    const jmethodID take = env->GetStaticMethodID(eventAlarms, "takeOpened", "(Landroid/content/Context;)Ljava/lang/String;");
    if (threw(env) || !take)
        return false;
    const auto text = static_cast<jstring>(env->CallStaticObjectMethod(eventAlarms, take, context));
    if (threw(env))
        return false;
    const QByteArray opened = utf8(env, text);
    if (opened.isEmpty() || opened.size() >= size)
        return false;
    memcpy(buffer, opened.constData(), size_t(opened.size()) + 1);
    return true;
}

// EventAlarms.java's side: Rust's answer at a reminder's time, and the
// coming list asked again (a restart, a change of time or zone, once a day),
// once DoseAlarms loaded and started Sioul's library; on a thread of Java's
// (Rust reads the calendars: never Android's main thread).
extern "C" JNIEXPORT jstring JNICALL Java_com_aurelienpierre_sioul_EventAlarms_nativeDecide(JNIEnv *env, jclass, jlong hours, jstring key)
{
    return answered(env, sioul_event_decide(handle(hours), utf8(env, key).constData()));
}

extern "C" JNIEXPORT jstring JNICALL Java_com_aurelienpierre_sioul_EventAlarms_nativeComing(JNIEnv *env, jclass, jlong hours, jstring zone)
{
    return answered(env, sioul_event_coming(handle(hours), utf8(env, zone).constData()));
}

// Do-not-disturb on every device and the phone in the background
// (crates/sioul-app/src/steps.rs, everywhere.rs; StepService.java): Rust's
// questions to StepService.call (starting and stopping the service, the
// list's people starred or not on this phone, the battery's exemption, the
// alarm of do-not-disturb's next end), answered in JSON and given back to
// sioul_android_dnd_free; null when Java gave none. Any thread, window or not.
extern "C" char *sioul_android_steps(const char *verb, const char *json)
{
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context || !verb || !json || !stepService)
        return nullptr;
    const LocalFrame frame(env);
    const jmethodID call = env->GetStaticMethodID(stepService, "call", "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;");
    if (threw(env) || !call)
        return nullptr;
    const auto answer = static_cast<jstring>(env->CallStaticObjectMethod(stepService, call, context, javaText(env, verb), javaText(env, json)));
    if (threw(env) || !answer)
        return nullptr;
    return strdup(utf8(env, answer).constData());
}

// Reading the contacts, asked from Settings ▸ Do not disturb to say who on
// the list is starred on this phone (never written): Qt's question, which
// needs Qt's Java side, there only with the window.
extern "C" void sioul_android_ask_contacts()
{
    if (!QtAndroidPrivate::javaVM() || !qGuiApp)
        return;
    QtAndroidPrivate::requestPermission(QStringLiteral("android.permission.READ_CONTACTS"));
}

// The background service's side, in its own process, once DoseAlarms loaded
// Sioul's library there: this process said to Rust, and a step on the
// service's thread (the phone kept awake meanwhile).
extern "C" JNIEXPORT void JNICALL Java_com_aurelienpierre_sioul_StepService_nativeService(JNIEnv *, jclass)
{
    sioul_steps_in_service();
}

// A step passed over, Sioul's window on the screen: what no longer stands let go.
extern "C" JNIEXPORT void JNICALL Java_com_aurelienpierre_sioul_StepService_nativePassed(JNIEnv *, jclass)
{
    sioul_steps_passed();
}

extern "C" JNIEXPORT jstring JNICALL Java_com_aurelienpierre_sioul_StepService_nativeStep(JNIEnv *env, jclass, jlong hours, jstring reason)
{
    return answered(env, sioul_steps_step(handle(hours), utf8(env, reason).constData()));
}

// The card's words now, without a step (a press of its calls' buttons shown at once).
extern "C" JNIEXPORT jstring JNICALL Java_com_aurelienpierre_sioul_StepService_nativeNote(JNIEnv *env, jclass, jlong hours)
{
    return answered(env, sioul_steps_note(handle(hours)));
}

// Do-not-disturb applied in Sioul's own process (DndReceiver.java), window or
// not, on a thread of Java's.
extern "C" JNIEXPORT jstring JNICALL Java_com_aurelienpierre_sioul_DndReceiver_nativeApply(JNIEnv *env, jclass, jlong hours)
{
    return answered(env, sioul_dnd_apply(handle(hours)));
}

// The phone's own do-not-disturb heard as it changed ({on}), and Sioul's tile
// pressed (DndReceiver.java, both ways): in Sioul's own process, window or not.
extern "C" JNIEXPORT jstring JNICALL Java_com_aurelienpierre_sioul_DndReceiver_nativeHeard(JNIEnv *env, jclass, jlong hours, jstring json)
{
    return answered(env, sioul_dnd_heard(handle(hours), utf8(env, json).constData()));
}

extern "C" JNIEXPORT jstring JNICALL Java_com_aurelienpierre_sioul_DndReceiver_nativeToggle(JNIEnv *env, jclass, jlong hours)
{
    return answered(env, sioul_dnd_toggle(handle(hours)));
}

// "Let everything through" pressed on the persistent notification (StepService's
// buttons, DndReceiver.java): {on, minutes}; in Sioul's own process, window or not.
extern "C" JNIEXPORT jstring JNICALL Java_com_aurelienpierre_sioul_DndReceiver_nativeThrough(JNIEnv *env, jclass, jlong hours, jstring json)
{
    return answered(env, sioul_dnd_through(handle(hours), utf8(env, json).constData()));
}

// Other apps' notifications (crates/sioul-app/src/appnotes.rs, AppNotes.java):
// Rust's questions to AppNotes.call (the access and Android's pages for it, an
// app's or a channel's notification settings, the contacts' permission),
// answered in JSON and given back to sioul_android_dnd_free; null when Java
// gave none. From the window's process, any thread.
extern "C" char *sioul_android_appnotes(const char *verb, const char *json)
{
    JNIEnv *env = jni();
    const jobject context = appContext.load();
    if (!env || !context || !verb || !json || !appNotes)
        return nullptr;
    const LocalFrame frame(env);
    const jmethodID call = env->GetStaticMethodID(appNotes, "call", "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;");
    if (threw(env) || !call)
        return nullptr;
    const auto answer = static_cast<jstring>(env->CallStaticObjectMethod(appNotes, call, context, javaText(env, verb), javaText(env, json)));
    if (threw(env) || !answer)
        return nullptr;
    return strdup(utf8(env, answer).constData());
}

// AppNotes.java's side, in the listener's own process once DoseAlarms loaded
// Sioul's library there: a notification decided, and what is held worked out
// again, on the listener's thread (never Android's main thread). What a
// notification says passes here in memory, to Rust, and nowhere else.
extern "C" JNIEXPORT jstring JNICALL Java_com_aurelienpierre_sioul_AppNotes_nativeDecide(JNIEnv *env, jclass, jlong hours, jstring json)
{
    return answered(env, sioul_appnotes_decide(handle(hours), utf8(env, json).constData()));
}

extern "C" JNIEXPORT jstring JNICALL Java_com_aurelienpierre_sioul_AppNotes_nativeReview(JNIEnv *env, jclass, jlong hours, jstring json)
{
    return answered(env, sioul_appnotes_review(handle(hours), utf8(env, json).constData()));
}

// The channels Sioul makes silent itself, on the listener's thread: what to
// change now, each one's importance written down first, each one done with.
// Packages and channels' ids pass here, never a notification's words.
extern "C" JNIEXPORT jstring JNICALL Java_com_aurelienpierre_sioul_AppNotes_nativeChannels(JNIEnv *env, jclass, jstring verb, jstring json)
{
    return answered(env, sioul_appnotes_channels(utf8(env, verb).constData(), utf8(env, json).constData()));
}

// What Sioul says in the shade of what it holds, on the listener's thread:
// the line's words, Show now. Apps' names pass here, never a notification's words.
extern "C" JNIEXPORT jstring JNICALL Java_com_aurelienpierre_sioul_AppNotes_nativeShade(JNIEnv *env, jclass, jstring verb, jstring json)
{
    return answered(env, sioul_appnotes_shade(utf8(env, verb).constData(), utf8(env, json).constData()));
}

// Replies from your computers, on the listener's thread: what is due, one
// checked, taken, what became of it, a notification gone. The words pass
// here in memory, from Rust to Java, and nowhere else.
extern "C" JNIEXPORT jstring JNICALL Java_com_aurelienpierre_sioul_AppNotes_nativeReply(JNIEnv *env, jclass, jstring verb, jstring json)
{
    return answered(env, sioul_replies_listener(utf8(env, verb).constData(), utf8(env, json).constData()));
}

int main(int, char *[])
{
    const QJniObject context = applicationContext();
    initialize(jni(), context.isValid() ? context.object() : nullptr);
    // Leaving Sioul from the recent apps destroys its activity: Qt's
    // QtActivityBase.onDestroy ends the process with System.exit(0) on
    // Android's main thread, and Qt's own thread, once main() has returned,
    // calls exit() as well (androidjnimain.cpp), both running the static
    // destructors while Android's drawing threads still work. One of those
    // aborted ("pthread_mutex_lock called on a destroyed mutex" in hwuiTask1,
    // docs/android.md, "Leaving"). Qt's exit is left out: Java's ends the
    // process alone. What Sioul keeps is written before main() returns
    // (sioul_app_run).
    setDefault("QT_ANDROID_NO_EXIT_CALL", "1");
    return sioul_app_run();
}

// Java's door to Sioul's own files (Door.java, crates/sioul-app/src/door.rs),
// in a process where DoseAlarms loaded Sioul's library: a file of Sioul's
// folders read or written through Rust, sealed when the profile is. A file
// there is none of: null. Any thread.
extern "C" JNIEXPORT jbyteArray JNICALL Java_com_aurelienpierre_sioul_Door_nativeRead(JNIEnv *env, jclass, jstring path)
{
    if (!path)
        return nullptr;
    uint8_t *bytes = nullptr;
    size_t length = 0;
    if (sioul_android_read(utf8(env, path).constData(), &bytes, &length) != 0)
        return nullptr;
    const jbyteArray out = length <= static_cast<size_t>(INT32_MAX) ? env->NewByteArray(static_cast<jsize>(length)) : nullptr;
    if (out && length > 0)
        env->SetByteArrayRegion(out, 0, static_cast<jsize>(length), reinterpret_cast<const jbyte *>(bytes));
    sioul_android_bytes_free(bytes, length);
    if (threw(env))
        return nullptr;
    return out;
}

// Set up for a read alone, in the :files process: Sioul's folders set, the keyring lent to Rust
// once, and none of Sioul's start (no security key, no putting back in clear finished, no store
// kept). Whether it is. Any thread.
static bool readyForAReadAlone(JNIEnv *env, jobject context)
{
    // Set up once it worked: a setup that failed (the keyring not ready yet) is tried again at the
    // next read, never kept as done for the life of the process (review 18 R18-9).
    static std::mutex setup;
    static bool ready = false;
    const std::lock_guard<std::mutex> held(setup);
    if (!ready) {
        const LocalFrame frame(env);
        setFolders(env, context);
        // Lent to Rust for good once it took it: a global reference, released when the setup failed.
        const jobject lent = env->NewGlobalRef(context);
        ready = sioul_android_init_reader(javaVm, lent);
        if (!ready)
            env->DeleteGlobalRef(lent);
    }
    return ready;
}

// Bytes Rust read, handed to Java, then given back to Rust; null when Java has no room for them.
static jbyteArray handedToJava(JNIEnv *env, uint8_t *bytes, size_t length)
{
    const jbyteArray out = length <= static_cast<size_t>(INT32_MAX) ? env->NewByteArray(static_cast<jsize>(length)) : nullptr;
    if (out && length > 0)
        env->SetByteArrayRegion(out, 0, static_cast<jsize>(length), reinterpret_cast<const jbyte *>(bytes));
    sioul_android_bytes_free(bytes, length);
    return threw(env) ? nullptr : out;
}

// The USB provider's read through the store (Door.readAlone, in the :files process): the file read
// alone, the store opened for it and closed after. Any thread.
extern "C" JNIEXPORT jbyteArray JNICALL Java_com_aurelienpierre_sioul_Door_nativeReadAlone(JNIEnv *env, jclass, jobject context, jstring path)
{
    if (!path || !context || !readyForAReadAlone(env, context))
        return nullptr;
    uint8_t *bytes = nullptr;
    size_t length = 0;
    if (sioul_android_read_alone(utf8(env, path).constData(), &bytes, &length) != 0)
        return nullptr;
    return handedToJava(env, bytes, length);
}

// What does not work and needs fixing (Door.issuesAlone, in the :files process), in plain text or
// JSON, the store opened for this read alone; null when it is closed. Any thread.
extern "C" JNIEXPORT jbyteArray JNICALL Java_com_aurelienpierre_sioul_Door_nativeIssuesAlone(JNIEnv *env, jclass, jobject context, jboolean json)
{
    if (!context || !readyForAReadAlone(env, context))
        return nullptr;
    uint8_t *bytes = nullptr;
    size_t length = 0;
    if (sioul_android_issues_alone(json == JNI_TRUE, &bytes, &length) != 0)
        return nullptr;
    return handedToJava(env, bytes, length);
}

extern "C" JNIEXPORT jboolean JNICALL Java_com_aurelienpierre_sioul_Door_nativeWrite(JNIEnv *env, jclass, jstring path, jbyteArray bytes)
{
    if (!path || !bytes)
        return JNI_FALSE;
    const jsize length = env->GetArrayLength(bytes);
    std::vector<uint8_t> copy(static_cast<size_t>(length));
    if (length > 0)
        env->GetByteArrayRegion(bytes, 0, length, reinterpret_cast<jbyte *>(copy.data()));
    if (threw(env))
        return JNI_FALSE;
    const bool written = sioul_android_write(utf8(env, path).constData(), copy.data(), copy.size());
    // What Java handed is wiped here once Rust wrote it.
    std::fill(copy.begin(), copy.end(), 0);
    return written ? JNI_TRUE : JNI_FALSE;
}

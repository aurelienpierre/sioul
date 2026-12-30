// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Line spacing for editable text. Qt Quick gives a TextArea no line height,
// and tight lines make a block of text a wall: each paragraph of its document
// gets the height asked here, again when text is loaded. A new line typed
// inherits its paragraph's spacing.

#pragma once

#include <QObject>
#include <QPointer>
#include <QQuickTextDocument>
#include <QtQml/qqmlregistration.h>

class TextSpacing : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QQuickTextDocument *document READ document WRITE setDocument NOTIFY documentChanged)
    Q_PROPERTY(double spacing READ spacing WRITE setSpacing NOTIFY spacingChanged)

public:
    explicit TextSpacing(QObject *parent = nullptr);

    QQuickTextDocument *document() const;
    void setDocument(QQuickTextDocument *document);
    qreal spacing() const;
    void setSpacing(qreal spacing);

    // The document's text from `start` to `end` replaced by `text`, as one
    // step of its undo (a TextArea's own remove and insert make two).
    // `field`, the TextArea, is what the QML tests' stand-in edits.
    Q_INVOKABLE void replace(QObject *field, int start, int end, const QString &text);

    // What `field`, a TextArea, holds, every character kept: its own `text`
    // (QTextDocument::toPlainText) gives each no-break space back as a space,
    // which would rewrite characters nobody touched. As long as `text`, place
    // for place. `given`, the text the field was given, is what the QML tests'
    // stand-in finds them in.
    Q_INVOKABLE QString written(QObject *field, const QString &given) const;

Q_SIGNALS:
    void documentChanged();
    void spacingChanged();

private:
    // Every paragraph without the asked height gets it; the others are left alone.
    void apply();

    QPointer<QQuickTextDocument> m_document;
    qreal m_spacing = 1.5;
    bool m_applying = false;
};

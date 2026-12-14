#include <QApplication>
#include <QWidget>
#include <QMimeData>
#include <QUrl>
#include <QDragEnterEvent>
#include <QDropEvent>

// Offscreen Qt event injection: exercises the same native boundary as a file manager.
extern "C" int flint_test_drop(const char *path) {
    QApplication::processEvents();
    for (QWidget *window : QApplication::topLevelWidgets()) {
        if (!window->isVisible()) continue;
        QMimeData mime;
        mime.setUrls({QUrl::fromLocalFile(QString::fromUtf8(path))});
        const QPoint point(window->width() * 3 / 4, window->height() / 2);
        QDragEnterEvent enter(point, Qt::CopyAction, &mime, Qt::LeftButton, Qt::NoModifier);
        QApplication::sendEvent(window, &enter);
        QDropEvent drop(point, Qt::CopyAction, &mime, Qt::LeftButton, Qt::NoModifier);
        QApplication::sendEvent(window, &drop);
        QApplication::processEvents();
        return drop.isAccepted() && drop.dropAction() == Qt::CopyAction;
    }
    return -1;
}

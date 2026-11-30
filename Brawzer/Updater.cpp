// Mise à jour de Brawzer depuis les releases GitHub (Linux : utilise curl et tar).
#include "Brawzer.h"
#include <QAction>
#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QMenu>
#include <QMessageBox>
#include <QProcess>
#include <QWidget>
#include <functional>

namespace Brawzer {

static constexpr auto release_api = "https://api.github.com/repos/Antitic/brawzer/releases/latest";

using Done = std::function<void(bool ok, QByteArray out)>;

static void run(QObject* ctx, QString const& program, QStringList const& args, Done done)
{
    auto* p = new QProcess(ctx);
    QObject::connect(p, &QProcess::finished, ctx, [p, done](int code, QProcess::ExitStatus st) {
        auto out = p->readAllStandardOutput();
        p->deleteLater();
        done(st == QProcess::NormalExit && code == 0, out);
    });
    QObject::connect(p, &QProcess::errorOccurred, ctx, [p, done](QProcess::ProcessError e) {
        if (e == QProcess::FailedToStart) { p->deleteLater(); done(false, {}); }
    });
    p->start(program, args);
}

static void fail(QWidget* w, QString const& why) { QMessageBox::warning(w, "Brawzer", "Mise à jour impossible : " + why); }

static void install(QWidget* w, QString const& root, QString const& tag, QString const& url)
{
    auto tmp = root + ".update.tar.gz";
    auto staging = root + ".new";
    QDir(staging).removeRecursively();
    QDir().mkpath(staging);
    run(w, "curl", { "-fsSL", "-o", tmp, url }, [=](bool ok, QByteArray) {
        if (!ok) return fail(w, "téléchargement échoué");
        run(w, "tar", { "xzf", tmp, "-C", staging }, [=](bool ok2, QByteArray) {
            QFile::remove(tmp);
            if (!ok2 || !QFile::exists(staging + "/share/brawzer/VERSION"))
                return fail(w, "archive invalide");
            auto old = root + ".old";
            QDir(old).removeRecursively();
            if (!QDir().rename(root, old) || !QDir().rename(staging, root)) {
                QDir().rename(old, root);
                return fail(w, "remplacement impossible (dossier non modifiable ?)");
            }
            QMessageBox::information(w, "Brawzer", "Mis à jour vers " + tag + ". Redémarrage…");
            QProcess::startDetached(QCoreApplication::applicationFilePath(), {});
            QCoreApplication::quit();
        });
    });
}

static void check(QWidget* w)
{
    auto root = QDir(QCoreApplication::applicationDirPath() + "/..").canonicalPath();
    QFile vf(root + "/share/brawzer/VERSION");
    QString current = vf.open(QIODevice::ReadOnly) ? QString::fromUtf8(vf.readAll()).trimmed() : QString();
    run(w, "curl", { "-fsSL", "-H", "Accept: application/vnd.github+json", release_api }, [=](bool ok, QByteArray out) {
        auto obj = QJsonDocument::fromJson(out).object();
        auto tag = obj["tag_name"].toString();
        auto assets = obj["assets"].toArray();
        if (!ok || tag.isEmpty() || assets.isEmpty())
            return fail(w, "aucune release trouvée");
        if (tag == current)
            return (void)QMessageBox::information(w, "Brawzer", "Brawzer est à jour (" + tag + ").");
        if (QMessageBox::question(w, "Brawzer", "Nouvelle version : " + tag + "\nInstaller maintenant ?") != QMessageBox::Yes)
            return;
        install(w, root, tag, assets[0].toObject()["browser_download_url"].toString());
    });
}

void add_update_action(QMenu& menu, QWidget* parent)
{
    auto* action = menu.addAction("Mettre à jour Brawzer…");
    QObject::connect(action, &QAction::triggered, parent, [parent] { check(parent); });
}

}

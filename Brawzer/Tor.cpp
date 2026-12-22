#include <UI/Qt/Brawzer/Brawzer.h>
#include <UI/Qt/Brawzer/Tor.h>
#include <UI/Qt/HubConnection.h>

#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QRegularExpression>
#include <QSettings>
#include <QStandardPaths>

namespace Brawzer {

namespace {

// Au-delà, le réseau bloque sans doute Tor : on réessaie avec des bridges.
constexpr int DIRECT_CONNECTION_TIMEOUT_MS = 40'000;

QSettings& preferences()
{
    static QSettings s_preferences(QStringLiteral("Dipherant"), QStringLiteral("brawzer"));
    return s_preferences;
}

QString tor_directory()
{
    auto next_to_browser = QCoreApplication::applicationDirPath();
    for (auto const& path : { qEnvironmentVariable("BRAWZER_TOR_DIR"), next_to_browser + "/../Resources/tor", next_to_browser + "/../share/brawzer/tor" }) {
        if (!path.isEmpty() && QFileInfo(path + "/tor/tor").isExecutable())
            return QDir(path).canonicalPath();
    }
    return {};
}

}

void prepare_network()
{
    // Lu par le Hub, qui hérite de l'environnement (voir scripts/hooks.py).
    if (preferences().value("tor/on", false).toBool())
        qputenv("BRAWZER_WAITS_FOR_TOR", "1");
    else
        qunsetenv("BRAWZER_WAITS_FOR_TOR");
}

Tor& Tor::the()
{
    static Tor* s_the = new Tor;
    return *s_the;
}

Tor::Tor()
    : QObject(qApp)
{
    m_fallback.setSingleShot(true);
    QObject::connect(&m_fallback, &QTimer::timeout, this, [this] {
        if (m_state == State::Connecting)
            start(QStringLiteral("snowflake"));
    });
}

QString Tor::bridge_mode() const { return preferences().value("tor/bridges", "auto").toString(); }
void Tor::set_bridge_mode(QString const& mode) { preferences().setValue("tor/bridges", mode); }
QStringList Tor::custom_bridges() const { return preferences().value("tor/custom").toStringList(); }
void Tor::set_custom_bridges(QStringList const& bridges) { preferences().setValue("tor/custom", bridges); }

void Tor::resume()
{
    if (m_state != State::Off || !qEnvironmentVariableIsSet("BRAWZER_WAITS_FOR_TOR"))
        return;
    m_protects = true;
    m_needs_reload = true;
    connect_to_network();
}

void Tor::connect_to_network()
{
    preferences().setValue("tor/on", true);
    auto mode = bridge_mode();
    start(mode == "auto" ? QString() : mode);
    if (mode == "auto" && m_state == State::Connecting)
        m_fallback.start(DIRECT_CONNECTION_TIMEOUT_MS);
}

void Tor::disconnect_from_network()
{
    preferences().setValue("tor/on", false);
    m_needs_reload = false;
    stop_process();
    if (std::exchange(m_protects, false))
        Ladybird::HubConnection::the().async_brawzer_set_tor_port(0);
    set_state(State::Off);
}

void Tor::start(QString const& bridges)
{
    stop_process();

    auto directory = tor_directory();
    if (directory.isEmpty()) {
        fail(QStringLiteral("Le programme Tor manque dans cette version de brawzer."));
        return;
    }

    QDir data(QStandardPaths::writableLocation(QStandardPaths::AppDataLocation) + "/tor");
    data.mkpath(".");
    QFile::setPermissions(data.path(), QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);

    m_port = 0;
    QString torrc;
    torrc += QStringLiteral("SocksPort auto IsolateDestAddr\n");
    torrc += QStringLiteral("DataDirectory \"%1\"\n").arg(data.path());
    torrc += QStringLiteral("GeoIPFile \"%1/data/geoip\"\nGeoIPv6File \"%1/data/geoip6\"\n").arg(directory);
    torrc += QStringLiteral("Log notice stdout\nAvoidDiskWrites 1\nDormantCanceledByStartup 1\n");
    torrc += QStringLiteral("__OwningControllerProcess %1\n").arg(QCoreApplication::applicationPid());

    if (!bridges.isEmpty()) {
        auto transports_path = directory + "/tor/pluggable_transports/";
        QFile file(transports_path + "pt_config.json");
        auto config = file.open(QFile::ReadOnly) ? QJsonDocument::fromJson(file.readAll()).object() : QJsonObject();

        auto lines = custom_bridges();
        if (bridges != "custom") {
            lines.clear();
            for (auto const& line : config["bridges"].toObject()[bridges].toArray())
                lines.append(line.toString());
        }
        if (lines.isEmpty()) {
            fail(QStringLiteral("Aucun bridge à utiliser. Ajoutes-en avec un clic droit sur l'œil."));
            return;
        }

        torrc += "UseBridges 1\n";
        for (auto const& plugin : config["pluggableTransports"].toObject())
            torrc += plugin.toString().replace("${pt_path}", transports_path) + "\n";
        for (auto line : lines) {
            line = line.trimmed();
            torrc += (line.startsWith("Bridge ", Qt::CaseInsensitive) ? line : "Bridge " + line) + "\n";
        }
    }

    QFile torrc_file(data.filePath("torrc"));
    if (!torrc_file.open(QFile::WriteOnly | QFile::Truncate) || torrc_file.write(torrc.toUtf8()) < 0) {
        fail(QStringLiteral("Impossible d'écrire les réglages de Tor."));
        return;
    }
    torrc_file.close();

    m_process = new QProcess(this);
    m_process->setProcessChannelMode(QProcess::MergedChannels);
    auto environment = QProcessEnvironment::systemEnvironment();
    environment.insert("LD_LIBRARY_PATH", directory + "/tor");
    m_process->setProcessEnvironment(environment);
    QObject::connect(m_process, &QProcess::readyRead, this, [this] { read_output(); });
    QObject::connect(m_process, &QProcess::finished, this, [this] { fail(QStringLiteral("Tor s'est arrêté.")); });
    QObject::connect(m_process, &QProcess::errorOccurred, this, [this](QProcess::ProcessError error) {
        if (error == QProcess::FailedToStart)
            fail(QStringLiteral("Tor n'a pas pu démarrer."));
    });

    m_progress = 0;
    // Une reconnexion après une coupure garde l'ancien port, qui ne répond plus : rien ne passe en direct entre-temps.
    set_state(State::Connecting);
    m_process->start(directory + "/tor/tor", { "--defaults-torrc", directory + "/data/none", "--ignore-missing-torrc", "-f", torrc_file.fileName() });
}

void Tor::stop_process()
{
    m_fallback.stop();
    if (!m_process)
        return;
    auto* process = std::exchange(m_process, nullptr);
    process->disconnect(this);
    process->kill();
    process->waitForFinished(1000);
    process->deleteLater();
}

void Tor::read_output()
{
    static QRegularExpression const s_bootstrap(QStringLiteral("Bootstrapped (\\d+)%"));
    static QRegularExpression const s_listener(QStringLiteral("Opened Socks listener.* on 127\\.0\\.0\\.1:(\\d+)"));
    while (m_process && m_process->canReadLine()) {
        auto line = QString::fromUtf8(m_process->readLine());
        if (auto listener = s_listener.match(line); listener.hasMatch())
            m_port = listener.captured(1).toUShort();
        auto match = s_bootstrap.match(line);
        if (!match.hasMatch() || m_state != State::Connecting)
            continue;
        m_progress = match.captured(1).toInt();
        if (m_progress < 100) {
            set_state(State::Connecting);
            continue;
        }
        if (m_port == 0) {
            fail(QStringLiteral("Tor n'a pas ouvert de port local."));
            return;
        }
        m_fallback.stop();
        Ladybird::HubConnection::the().async_brawzer_set_tor_port(m_port);
        m_protects = true;
        set_state(State::On);
    }
}

void Tor::fail(QString const& reason)
{
    stop_process();
    if (!m_protects)
        preferences().setValue("tor/on", false);
    set_state(m_protects ? State::Cut : State::Off);
    if (on_cut)
        on_cut(reason);
}

void Tor::set_state(State state)
{
    m_state = state;
    m_observers.removeIf([](auto const& entry) { return entry.first.isNull(); });
    for (auto const& [observer, callback] : m_observers)
        callback();
}

void Tor::observe(QObject* observer, std::function<void()> callback)
{
    m_observers.append({ observer, std::move(callback) });
}

}

#pragma once

#include <QList>
#include <QObject>
#include <QPair>
#include <QPointer>
#include <QProcess>
#include <QString>
#include <QTimer>

#include <functional>
#include <utility>

namespace Brawzer {

// Le programme Tor officiel, lancé et surveillé par le navigateur. Tant que Tor est voulu, le réseau reste dirigé vers
// lui : s'il tombe, les pages ne chargent plus, mais rien ne repasse par la connexion directe sans un choix explicite.
class Tor final : public QObject {
public:
    enum class State {
        Off,
        Connecting,
        On,
        Cut,
    };

    static Tor& the();

    State state() const { return m_state; }
    int progress() const { return m_progress; }
    bool protects() const { return m_protects; }

    // Si Tor était actif à la dernière fermeture, le relance. Le réseau est déjà bloqué par prepare_network().
    void resume();
    // Vrai une seule fois, quand Tor répond après resume() : les pages rouvertes entre-temps n'ont rien pu charger.
    bool take_needs_reload() { return m_state == State::On && std::exchange(m_needs_reload, false); }

    void connect_to_network();
    void disconnect_from_network();

    // « auto », « obfs4 », « snowflake », « meek » ou « custom ».
    QString bridge_mode() const;
    void set_bridge_mode(QString const&);
    QStringList custom_bridges() const;
    void set_custom_bridges(QStringList const&);

    // Chaque fenêtre a son œil, donc les changements sont annoncés à tous.
    void observe(QObject* observer, std::function<void()>);
    std::function<void(QString const& reason)> on_cut;

private:
    Tor();

    void start(QString const& bridges);
    void stop_process();
    void read_output();
    void fail(QString const& reason);
    void set_state(State);

    State m_state { State::Off };
    // Le réseau est dirigé vers Tor, qu'il réponde ou non.
    bool m_protects { false };
    bool m_needs_reload { false };
    int m_progress { 0 };
    quint16 m_port { 0 };
    QProcess* m_process { nullptr };
    QTimer m_fallback;
    QList<QPair<QPointer<QObject>, std::function<void()>>> m_observers;
};

}

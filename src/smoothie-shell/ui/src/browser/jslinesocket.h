#pragma once

#include <QByteArray>
#include <QIODevice>
#include <QString>

class JsLineSocket : public QIODevice
{
    Q_OBJECT
public:
    enum LocalSocketState { UnconnectedState, ConnectingState, ConnectedState, ClosingState };
    Q_ENUM(LocalSocketState)

    explicit JsLineSocket(QObject *parent = nullptr);
    ~JsLineSocket() override;

    void connectToServer(const QString &name);
    void disconnectFromServer();
    void abort();
    LocalSocketState state() const { return m_state; }
    void setReadBufferSize(qint64) {}

    bool isSequential() const override { return true; }
    qint64 bytesAvailable() const override;
    bool canReadLine() const override;

    void opened();
    void received(const QByteArray &bytes);
    void ended();

Q_SIGNALS:
    void connected();
    void disconnected();
    void errorOccurred();
    void stateChanged(JsLineSocket::LocalSocketState state);

protected:
    qint64 readData(char *data, qint64 maxSize) override;
    qint64 readLineData(char *data, qint64 maxSize) override;
    qint64 writeData(const char *data, qint64 size) override;

private:
    void failed();
    void setState(LocalSocketState state);

    int m_id;
    LocalSocketState m_state = UnconnectedState;
    QByteArray m_in;
};

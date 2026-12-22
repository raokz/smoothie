#pragma once

#include "springmath.h"

#include <QObject>
#include <QPointF>
#include <QPointer>
#include <QQmlParserStatus>
#include <QTimer>
#include <QtQml/qqmlregistration.h>
#include <atomic>
#include <vector>

class QQuickWindow;

class Animated
{
public:
    virtual ~Animated() = default;
    virtual bool advance(double dt) = 0;
    virtual bool finish() = 0;
};

class FrameClock : public QObject
{
    Q_OBJECT
public:
    static constexpr const char *kDrawnOffscreen = "drawnOffscreen";
    static FrameClock *of(QQuickWindow *window);
    static void attach(QQuickWindow *window);
    static bool busy(QQuickWindow *window);
    static bool springsMoving(QQuickWindow *window);
    void add(Animated *animated);
    void remove(Animated *animated);

private:
    explicit FrameClock(QQuickWindow *window);
    void tick();
    void visibilityChanged(bool visible);
    void frameSwapped();
    bool idle() const;
    double secondsSinceLastFrame(double now) const;

    QQuickWindow *m_window;
    std::vector<Animated *> m_items;
    double m_lastTick = -1;
    bool m_ticking = false;
    std::atomic<bool> m_awaitingFirstFrame = false;
    std::atomic<double> m_firstFrameAt = 0;
};

QQuickWindow *windowOf(QObject *object);
bool presenting(QQuickWindow *window);
double monotonicNow();

class Spring : public QObject, public QQmlParserStatus, public Animated
{
    Q_OBJECT
    QML_ELEMENT
    Q_INTERFACES(QQmlParserStatus)
    Q_PROPERTY(double value READ value WRITE setValue NOTIFY valueChanged)
    Q_PROPERTY(double target READ target WRITE setTarget NOTIFY targetChanged)
    Q_PROPERTY(double speed READ speed WRITE setSpeed NOTIFY valueChanged)
    Q_PROPERTY(QPointF feel READ feel WRITE setFeel NOTIFY feelChanged)
    Q_PROPERTY(double precision READ precision WRITE setPrecision NOTIFY precisionChanged)
    Q_PROPERTY(bool running READ running NOTIFY runningChanged)
public:
    explicit Spring(QObject *parent = nullptr);
    ~Spring() override;

    double value() const { return m_value; }
    double target() const { return m_target; }
    double speed() const { return m_speed; }
    QPointF feel() const { return m_feel; }
    double precision() const { return m_precision; }
    bool running() const { return m_running; }
    void setValue(double value);
    void setTarget(double target);
    void setSpeed(double speed);
    void setFeel(QPointF feel);
    void setPrecision(double precision);
    Q_INVOKABLE void jump(double value);
    Q_INVOKABLE void stop();
    Q_INVOKABLE double speedPeakingAt(double distance) const;

    void classBegin() override {}
    void componentComplete() override;
    bool advance(double dt) override;
    bool finish() override;

Q_SIGNALS:
    void valueChanged();
    void targetChanged();
    void feelChanged();
    void precisionChanged();
    void runningChanged();
    void settled();

private:
    void start();
    bool atRest() const { return m_value == m_target && m_speed == 0; }

    double m_value = 0, m_speed = 0, m_target = 0, m_k = 0, m_c = 0;
    double m_precision = motion::kSettledDistance;
    QPointF m_feel;
    bool m_running = false, m_complete = false, m_valueSet = false;
    QPointer<FrameClock> m_clock;
};

class Envelope : public QObject, public Animated
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(double value READ value NOTIFY valueChanged)
    Q_PROPERTY(double target READ target WRITE setTarget NOTIFY targetChanged)
    Q_PROPERTY(QPointF feel MEMBER m_feel NOTIFY feelChanged)
public:
    explicit Envelope(QObject *parent = nullptr) : QObject(parent) {}
    ~Envelope() override;
    double value() const { return m_value; }
    double target() const { return m_target; }
    void setTarget(double target);
    Q_INVOKABLE void jump(double value);
    bool advance(double dt) override;
    bool finish() override;

Q_SIGNALS:
    void valueChanged();
    void targetChanged();
    void feelChanged();

private:
    double m_value = 0, m_target = 0;
    QPointF m_feel{0.025, 0.22};
    bool m_running = false;
    QPointer<FrameClock> m_clock;
};

class FrameTicker : public QObject, public QQmlParserStatus, public Animated
{
    Q_OBJECT
    QML_ELEMENT
    Q_INTERFACES(QQmlParserStatus)
    Q_PROPERTY(bool running READ running WRITE setRunning NOTIFY runningChanged)
    Q_PROPERTY(int interval READ interval WRITE setInterval NOTIFY intervalChanged)
public:
    explicit FrameTicker(QObject *parent = nullptr);
    ~FrameTicker() override;
    bool running() const { return m_running; }
    void setRunning(bool running);
    int interval() const { return m_interval; }
    void setInterval(int interval);
    void classBegin() override {}
    void componentComplete() override;
    bool advance(double dt) override;
    bool finish() override { return false; }

Q_SIGNALS:
    void runningChanged();
    void intervalChanged();
    void tick(double dt);

private:
    void followWindow();
    bool m_running = false, m_complete = false;
    int m_interval = 0;
    double m_lastTickAt = -1;
    QTimer m_wake;
    QPointer<FrameClock> m_clock;
};

class Feels : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
#define SMOOTHIE_FEEL(name, key)                                                                       \
    Q_PROPERTY(QPointF name READ name CONSTANT)                                                    \
public:                                                                                            \
    static QPointF name() { return spring(QStringLiteral(key)); }                                  \
                                                                                                   \
private:
    SMOOTHIE_FEEL(enter, "ENTER")
    SMOOTHIE_FEEL(leave, "LEAVE")
    SMOOTHIE_FEEL(fade, "FADE")
    SMOOTHIE_FEEL(glide, "GLIDE")
    SMOOTHIE_FEEL(drift, "DRIFT")
    SMOOTHIE_FEEL(unfold, "UNFOLD")
    SMOOTHIE_FEEL(arrive, "ARRIVE")
    SMOOTHIE_FEEL(fit, "FIT")
    SMOOTHIE_FEEL(snap, "SNAP")
    SMOOTHIE_FEEL(pop, "POP")
    SMOOTHIE_FEEL(wobble, "WOBBLE")
    SMOOTHIE_FEEL(press, "PRESS")
    SMOOTHIE_FEEL(stretch, "STRETCH")
    SMOOTHIE_FEEL(track, "TRACK")
    SMOOTHIE_FEEL(page, "PAGE")
    SMOOTHIE_FEEL(cover, "COVER")
    SMOOTHIE_FEEL(melt, "MELT")
    SMOOTHIE_FEEL(lead, "LEAD")
    SMOOTHIE_FEEL(trail, "TRAIL")
    SMOOTHIE_FEEL(reveal, "REVEAL")
    SMOOTHIE_FEEL(thrown, "THROW")
    SMOOTHIE_FEEL(slide, "SLIDE")
    SMOOTHIE_FEEL(coast, "COAST")
    SMOOTHIE_FEEL(breath, "BREATH")
#undef SMOOTHIE_FEEL
#define SMOOTHIE_ENVELOPE(name, key)                                                                   \
    Q_PROPERTY(QPointF name READ name CONSTANT)                                                    \
public:                                                                                            \
    static QPointF name() { return envelope(QStringLiteral(key)); }                                \
                                                                                                   \
private:
    SMOOTHIE_ENVELOPE(voice, "VOICE")
    SMOOTHIE_ENVELOPE(aura, "AURA")
    SMOOTHIE_ENVELOPE(syllable, "SYLLABLE")
    SMOOTHIE_ENVELOPE(wash, "WASH")
    SMOOTHIE_ENVELOPE(shade, "SHADE")
    SMOOTHIE_ENVELOPE(shift, "SHIFT")
    SMOOTHIE_ENVELOPE(ink, "INK")
#undef SMOOTHIE_ENVELOPE
    Q_PROPERTY(int leaveLimitMs READ leaveLimitMs CONSTANT)
    Q_PROPERTY(double pressScale READ pressScale CONSTANT)
    Q_PROPERTY(double tripShrink READ tripShrink CONSTANT)
public:
    explicit Feels(QObject *parent = nullptr) : QObject(parent) {}
    static int leaveLimitMs() { return int(number(QStringLiteral("LEAVE_LIMIT_MS"))); }
    static double pressScale() { return number(QStringLiteral("PRESS_SCALE")); }
    static double tripShrink() { return number(QStringLiteral("TRIP_SHRINK")); }
    static void load();

private:
    static QPointF spring(const QString &name);
    static QPointF envelope(const QString &name);
    static double number(const QString &name);
};

import QtQml

QtObject {
    id: root

    property int graceMs: 3000

    // internal state
    property bool _playing: false
    property bool _lastKnown: false
    property bool _pending: false
    property double _deadline: 0

    // public read-only binding target
    readonly property bool playing: _playing

    function _result(changed) {
        return {
            state: {
                playing: _playing,
                lastKnown: _lastKnown,
                pending: _pending,
                deadline: _deadline
            },
            changed: changed
        }
    }

    // command(desired, now) -> apply optimistic immediately
    function command(desired, now) {
        const previousPlaying = _playing
        const changed = (previousPlaying !== desired)
        _playing = desired
        _lastKnown = previousPlaying
        _pending = true
        _deadline = now + graceMs
        return _result(changed)
    }

    function statusUpdate(actual, now) {
        if (!_pending) {
            // no pending command: just adopt actual
            const changed = (_playing !== actual)
            _playing = actual
            _lastKnown = actual
            _pending = false
            _deadline = 0
            return _result(changed)
        }
        // pending command in flight
        if (actual === _playing) {
            // confirmed
            _pending = false
            _lastKnown = actual
            _deadline = 0
            return _result(false)
        }
        // actual differs from optimistic
        if (now < _deadline) {
            // within grace: ignore obsolete
            return _result(false)
        }
        // grace expired: revert to actual
        _playing = actual
        _pending = false
        _lastKnown = actual
        _deadline = 0
        return _result(true)
    }

    function commandFailed() {
        if (!_pending) return _result(false)
        _playing = _lastKnown
        _pending = false
        _deadline = 0
        return _result(true)
    }
}

import QtTest 1.0
import PlaybackOptimism 1.0

TestCase {
    id: testCase
    name: "PlaybackOptimism"

    property double now: 1000000
    property double graceMs: 3000

    function advance(ms) {
        now += ms
        return now
    }

    function test_command_pause_sets_optimistic_immediately() {
        var opt = Qt.createQmlObject('import PlaybackOptimism 1.0; PlaybackOptimism { graceMs: 3000 }', testCase)
        compare(opt.playing, false)

        var r1 = opt.command(true, now)
        compare(r1.state.playing, true)
        compare(r1.state.pending, true)
        compare(r1.changed, true)

        var r2 = opt.command(false, now)
        compare(r2.state.playing, false)
        compare(r2.state.pending, true)
        compare(r2.changed, true)
    }

    function test_statusUpdate_obsolete_within_grace_ignored() {
        var opt = Qt.createQmlObject('import PlaybackOptimism 1.0; PlaybackOptimism { graceMs: 3000 }', testCase)

        var r1 = opt.command(false, now)
        compare(r1.state.playing, false)
        compare(r1.state.pending, true)

        var r2 = opt.statusUpdate(true, advance(1000))
        compare(r2.state.playing, false)
        compare(r2.state.pending, true)
        compare(r2.changed, false)
    }

    function test_statusUpdate_confirms_clears_pending() {
        var opt = Qt.createQmlObject('import PlaybackOptimism 1.0; PlaybackOptimism { graceMs: 3000 }', testCase)

        var r1 = opt.command(false, now)
        compare(r1.state.pending, true)

        var r2 = opt.statusUpdate(false, advance(1000))
        compare(r2.state.pending, false)
        compare(r2.state.playing, false)
        compare(r2.changed, false)
    }

    function test_statusUpdate_expired_grace_reverts() {
        var opt = Qt.createQmlObject('import PlaybackOptimism 1.0; PlaybackOptimism { graceMs: 3000 }', testCase)

        var r1 = opt.command(false, now)
        compare(r1.state.playing, false)
        compare(r1.state.pending, true)

        var r2 = opt.statusUpdate(true, advance(4000))
        compare(r2.state.pending, false)
        compare(r2.state.playing, true)
        compare(r2.changed, true)
    }

    function test_commandFailed_reverts_to_lastKnown() {
        var opt = Qt.createQmlObject('import PlaybackOptimism 1.0; PlaybackOptimism { graceMs: 3000 }', testCase)

        opt.statusUpdate(true, now)
        var r1 = opt.command(false, now)
        compare(r1.state.playing, false)
        compare(r1.state.lastKnown, true)
        compare(r1.state.pending, true)

        var r2 = opt.commandFailed()
        compare(r2.state.pending, false)
        compare(r2.state.playing, true)
        compare(r2.changed, true)
    }

    function test_multiple_commands_last_wins() {
        var opt = Qt.createQmlObject('import PlaybackOptimism 1.0; PlaybackOptimism { graceMs: 3000 }', testCase)

        opt.command(true, now)
        var r2 = opt.command(false, advance(10))
        compare(r2.state.playing, false)
        compare(r2.state.pending, true)

        var r3 = opt.statusUpdate(false, advance(100))
        compare(r3.state.pending, false)
        compare(r3.state.playing, false)
    }
}

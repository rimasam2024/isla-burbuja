package com.islaburbuja.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

class LiveUpdateModelTest {
    private fun spec(
        key: String = "0|com.taxi|1|null|10",
        source: String = "com.taxi",
        own: String = "com.islaburbuja.android",
        title: String = "Tu taxi llega",
        body: String = "A 3 min",
        progress: Int = 40,
        max: Int = 100,
    ) = liveUpdateSpec(key, source, own, title, body, progress, max)

    @Test fun ignoresOwnPackage() = assertNull(spec(source = "com.islaburbuja.android"))

    @Test fun ignoresInvalidMax() {
        assertNull(spec(max = 0))
        assertNull(spec(max = -5))
    }

    @Test fun ignoresNegativeProgress() = assertNull(spec(progress = -1))

    @Test fun ignoresBlankTitle() = assertNull(spec(title = "   "))

    @Test fun clampsProgressToMax() = assertEquals(100, spec(progress = 150)!!.progress)

    @Test fun sameKeyGivesSameId() = assertEquals(spec(progress = 10)!!.notificationId, spec(progress = 90)!!.notificationId)

    @Test fun differentKeysGiveDifferentIds() = assertNotEquals(spec(key = "a")!!.notificationId, spec(key = "b")!!.notificationId)

    @Test fun publishesMidProgressWhenEnabledAndAvailable() =
        assertEquals(LiveUpdateAction.PUBLISH, liveUpdateAction(enabled = true, available = true, progress = 40, max = 100))

    @Test fun cancelsWhenSwitchIsOff() =
        assertEquals(LiveUpdateAction.CANCEL, liveUpdateAction(enabled = false, available = true, progress = 40, max = 100))

    @Test fun cancelsWhenPromotionIsUnavailable() =
        assertEquals(LiveUpdateAction.CANCEL, liveUpdateAction(enabled = true, available = false, progress = 40, max = 100))

    @Test fun cancelsWhenProgressReachesMax() =
        assertEquals(LiveUpdateAction.CANCEL, liveUpdateAction(enabled = true, available = true, progress = 100, max = 100))

    @Test fun cancelsWhenMaxIsInvalid() =
        assertEquals(LiveUpdateAction.CANCEL, liveUpdateAction(enabled = true, available = true, progress = 0, max = 0))

    @Test fun mapsFieldsForValidInput() {
        val s = spec()
        assertNotNull(s)
        assertEquals(LiveUpdateSpec("0|com.taxi|1|null|10".hashCode(), "Tu taxi llega", "A 3 min", 40, 100), s)
    }
}

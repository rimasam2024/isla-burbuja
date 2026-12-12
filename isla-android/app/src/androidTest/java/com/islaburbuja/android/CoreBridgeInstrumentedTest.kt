package com.islaburbuja.android

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.isla_core.coreHello

@RunWith(AndroidJUnit4::class)
class CoreBridgeInstrumentedTest {
    @Test
    fun coreHelloIncludesIslandName() {
        assertTrue(coreHello("Isla").contains("Isla"))
    }
}

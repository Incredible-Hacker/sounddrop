package com.sounddrop.app

import com.sounddrop.app.data.PairingParser
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PairingParserTest {
    @Test
    fun validatesSixDigitPin() {
        assertTrue(PairingParser.isValidPin("482910"))
        assertFalse(PairingParser.isValidPin("12345"))
        assertFalse(PairingParser.isValidPin("abcdef"))
    }
}

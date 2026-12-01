package com.chethan616.clearpdf.ui.utils

import java.util.Locale
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class AppLocaleTest {
    @Test
    fun vietnameseIsAvailableAndRegionalTagsUseItsTranslation() {
        assertTrue(AppLocale.supportedTags.contains("vi"))
        assertEquals("vi", AppLocale.normalize("vi-VN"))
        assertEquals("vi", AppLocale.normalize("vi_VN"))
    }

    @Test
    fun unsupportedRegionsUseAvailableBaseLanguage() {
        assertEquals("fr", AppLocale.normalize("fr-CA"))
        assertEquals("en", AppLocale.normalize("xx-YY"))
    }

    @Test
    fun simplifiedChineseScriptTagsStaySimplifiedChinese() {
        assertEquals("zh-CN", AppLocale.normalize("zh-Hans-TW"))
        assertTrue(AppLocale.isSimplifiedChinese(Locale.forLanguageTag("zh-Hans")))
    }
}

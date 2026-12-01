package com.chethan616.clearpdf.ui.utils

import java.util.Locale
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class AppLocaleTest {
    @Test
    fun vietnameseIsSelectableAndRegionalTagsUseItsTranslation() {
        assertTrue(AppLocale.supportedTags.contains("vi"))
        assertEquals("vi", AppLocale.normalize("vi"))
        assertEquals("vi", AppLocale.normalize("vi-VN"))
        assertEquals("vi", AppLocale.normalize("vi_VN"))
    }

    @Test
    fun regionalVariantsUseAnAvailableBaseLanguage() {
        assertEquals("fr", AppLocale.normalize("fr-CA"))
        assertEquals("pt-BR", AppLocale.normalize("pt-BR"))
        assertEquals("en", AppLocale.normalize("xx-YY"))
        assertEquals("", AppLocale.normalize(""))
    }

    @Test
    fun simplifiedChineseScriptTagsStaySimplifiedChinese() {
        assertEquals("zh-CN", AppLocale.normalize("zh-Hans-TW"))
        assertTrue(AppLocale.isSimplifiedChinese(Locale.forLanguageTag("zh-Hans")))
    }
}

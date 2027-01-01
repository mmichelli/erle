package no.michelli.erle

import java.util.Locale

/**
 * Which language the phone may listen in. Languages are tags, like `nb-NO`. Erle has no setting for
 * them, so they are the ones the phone itself is set to.
 */
object Tongues {
    /** The language of a tag, whatever the country. Norwegian is written in three ways. */
    fun of(tag: String): String = Locale.forLanguageTag(tag.replace('_', '-')).language.let { if (it == "nb" || it == "nn") "no" else it }

    /** Each language once, in order. */
    fun each(tags: List<String>) = tags.filter { of(it).isNotEmpty() }.distinctBy(::of)

    /** The one of [there] for [tag]: the same, or else the language from another country. */
    fun like(tag: String, there: List<String>) =
        there.firstOrNull { it.replace('_', '-').equals(tag, ignoreCase = true) } ?: there.firstOrNull { of(it) == of(tag) }

    /**
     * What to listen in first, or null if the phone must not. With more than one language in use the
     * phone has to [tell] which was spoken, or Norwegian would be written down as English words.
     */
    fun first(used: List<String>, ready: List<String>, tell: Boolean): String? {
        val each = each(used)
        if (each.size > 1 && !tell) return null
        return each.firstNotNullOfOrNull { like(it, ready) }
    }

    sealed class Next {
        object Keep : Next()
        object Wait : Next()
        data class Again(val tag: String) : Next()
    }

    /** It was listened to in [tag], and the phone was sure that it heard [spoken]. */
    fun next(used: List<String>, ready: List<String>, tag: String, spoken: Collection<String>): Next {
        if (each(used).size < 2) return Next.Keep
        val one = spoken.distinctBy(::of).singleOrNull() ?: return Next.Wait       // it cannot say, or both
        if (of(one) == of(tag)) return Next.Keep
        return like(one, ready)?.let { Next.Again(it) } ?: Next.Wait
    }

    /** As a person calls it. */
    fun name(tag: String): String = Locale.forLanguageTag(tag.replace('_', '-')).getDisplayName(Locale.ENGLISH)
    fun short(tag: String): String = Locale.forLanguageTag(tag.replace('_', '-')).let { if (of(tag) == "no") "Norwegian" else it.getDisplayLanguage(Locale.ENGLISH) }
}

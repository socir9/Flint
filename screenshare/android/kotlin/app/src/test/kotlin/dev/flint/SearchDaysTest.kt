package dev.flint

import java.time.LocalDate
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Test

class SearchDaysTest {
    @Test
    fun groupsByLocalDayAndSortsByActualTimestamp() {
        val hits = listOf(
            SearchHit("old", "", "2026-01-01T22:30:00Z"),
            SearchHit("invalid", "", ""),
            SearchHit("new", "", "2026-01-01T23:30:00Z"),
            SearchHit("middle", "", "2026-01-02T00:10:00+01:00"),
        )
        val groups = searchDays(hits, ZoneId.of("Europe/Warsaw"))
        assertEquals(listOf(LocalDate.of(2026, 1, 2), LocalDate.of(2026, 1, 1), null), groups.keys.toList())
        assertEquals(listOf("new", "middle", "old", "invalid"), groups.values.flatten().map(SearchHit::id))
    }
}

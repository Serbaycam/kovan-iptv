package tr.kovan.iptv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import tr.kovan.iptv.data.api.XtreamClient
import tr.kovan.iptv.data.model.Account
import tr.kovan.iptv.data.model.ContentKind
import tr.kovan.iptv.data.model.LiveFormat
import tr.kovan.iptv.data.util.TextUtil

class XtreamParserTest {

    @Test
    fun turkishSearchNormalizationMatchesCaseAndDiacritics() {
        assertEquals("istanbul sarki oglen ucak", TextUtil.normalizeSearchText("İSTANBUL   Şarkı Öğlen Uçak"))
        assertEquals("isik gokkusagi", TextUtil.normalizeSearchText("IŞIK Gökkuşağı"))
    }

    @Test
    fun qualityBadgeDetects4kQhdHevcFhdHd() {
        assertEquals("4K", TextUtil.detectQualityBadge("TR: beIN Sports 1 UHD 4K"))
        assertEquals("QHD", TextUtil.detectQualityBadge("TR: TRT 1 QHD 50FPS"))
        assertEquals("HEVC", TextUtil.detectQualityBadge("TR: Kanal D HEVC"))
        assertEquals("FHD", TextUtil.detectQualityBadge("Sinema 1080p"))
        assertEquals("HD", TextUtil.detectQualityBadge("Haber HD"))
        assertNull(TextUtil.detectQualityBadge("Radyo Kanal"))
    }

    @Test
    fun m3uCredentialExtractorParsesGetPhpUrls() {
        val creds = TextUtil.parseM3uCredentials(
            "http://example.org:8080/get.php?username=demo%40user&password=secret123&type=m3u_plus&output=ts",
        )
        assertNotNull(creds)
        assertEquals("http://example.org:8080", creds!!.serverUrl)
        assertEquals("demo@user", creds.username)
        assertEquals("secret123", creds.password)
    }

    @Test
    fun epgDecoderHandlesBase64AndPlainText() {
        // "Ana Haber Bülteni" in UTF-8 Base64: QW5hIEhhYmVyIELDvGx0ZW5p
        assertEquals("Ana Haber Bülteni", TextUtil.decodeEpgText("QW5hIEhhYmVyIELDvGx0ZW5p"))
        assertEquals("Canlı Maç Yayını", TextUtil.decodeEpgText("Canlı Maç Yayını"))
    }

    @Test
    fun xuiOneDuplicateReleaseDateSeriesListParsesCleanly() {
        val raw = """
            [
              {
                "num": 1,
                "name": "Kurtlar Vadisi",
                "series_id": "4201",
                "cover": "http://cdn.example/kv.jpg",
                "plot": "Efsane dizi",
                "cast": "Necati Şaşmaz",
                "director": "Osman Sınav",
                "genre": "Aksiyon",
                "releaseDate": "2003-01-15",
                "release_date": "2003-01-15",
                "last_modified": "1730000000",
                "rating": "8.4",
                "rating_5based": 4.2,
                "backdrop_path": ["http://cdn.example/bg1.jpg"],
                "youtube_trailer": "abc123",
                "category_id": "12"
              },
              {
                "num": 2,
                "name": "+18 Yetişkin Dizi",
                "series_id": 4202,
                "release_date": "",
                "year": "2024",
                "backdrop_path": "http://cdn.example/bg2.jpg",
                "category_id": "99"
              }
            ]
        """.trimIndent()

        val items = XtreamClient.parseSeriesItems(1L, raw, setOf("99"))
        assertEquals(2, items.size)
        assertEquals(4201L, items[0].seriesId)
        assertEquals("2003-01-15", items[0].releaseDate)
        assertEquals("http://cdn.example/bg1.jpg", items[0].backdropUrl)
        assertFalse(items[0].isAdult)

        assertEquals(4202L, items[1].seriesId)
        assertEquals("2024", items[1].releaseDate)
        assertEquals("http://cdn.example/bg2.jpg", items[1].backdropUrl)
        assertTrue(items[1].isAdult)
    }

    @Test
    fun phpMapShapedCategoriesAndVodListsStreamWithoutError() {
        val mapJson = """
            {
              "0": {"category_id": "10", "category_name": "TR: Ulusal", "parent_id": 0},
              "1": {"category_id": 20, "category_name": "TR: Spor", "parent_id": "0"}
            }
        """.trimIndent()
        val cats = XtreamClient.parseCategories(1L, ContentKind.LIVE, mapJson)
        assertEquals(2, cats.size)
        assertEquals("10", cats[0].categoryId)
        assertEquals("20", cats[1].categoryId)

        val emptyPhp = "{}"
        assertTrue(XtreamClient.parseVodStreams(1L, emptyPhp, emptySet()).isEmpty())
    }

    @Test
    fun seriesInfoHandlesBothArrayAndObjectEpisodesAndEmptyInfoArray() {
        val raw = """
            {
              "info": [],
              "episodes": {
                "1": [
                  {
                    "id": "9001",
                    "episode_num": "1",
                    "title": "Bölüm 1",
                    "container_extension": "mkv",
                    "season": 1,
                    "info": {
                      "duration": "00:52:30",
                      "duration_secs": 3150,
                      "movie_image": "http://cdn.example/ep1.jpg"
                    }
                  },
                  {
                    "id": 9002,
                    "episode_num": 2,
                    "title": "Bölüm 2",
                    "container_extension": "mp4",
                    "info": []
                  }
                ]
              }
            }
        """.trimIndent()

        val details = XtreamClient.parseSeriesInfo(4201L, raw)
        assertEquals(1, details.episodesBySeason.size)
        val eps = details.episodesBySeason[1]
        assertNotNull(eps)
        assertEquals(2, eps!!.size)
        assertEquals(9001L, eps[0].id)
        assertEquals("mkv", eps[0].containerExtension)
        assertEquals(3150.0, eps[0].durationSecs, 0.01)
        assertEquals(9002L, eps[1].id)
        assertEquals(2, eps[1].episodeNum)
    }

    @Test
    fun streamUrlBuildersFormatCorrectly() {
        val acc = Account(
            id = 1L,
            name = "Test",
            serverUrl = "http://panel.example:8080/",
            username = "u1",
            password = "p1",
        )
        assertEquals("http://panel.example:8080/live/u1/p1/55.ts", XtreamClient.liveStreamUrl(acc, 55L, LiveFormat.TS))
        assertEquals("http://panel.example:8080/live/u1/p1/55.m3u8", XtreamClient.liveStreamUrl(acc, 55L, LiveFormat.HLS))
        assertEquals("http://panel.example:8080/movie/u1/p1/77.mkv", XtreamClient.vodStreamUrl(acc, 77L, ".mkv"))
        assertEquals("http://panel.example:8080/series/u1/p1/88.mp4", XtreamClient.seriesEpisodeUrl(acc, 88L, ""))
    }
}

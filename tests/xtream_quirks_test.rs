use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use kovan_iptv::models::ContentKind;
use kovan_iptv::util::{
    decode_epg_text, detect_quality_badge, extract_year, normalize_search_text,
    normalize_server_url, parse_duration_secs, parse_m3u_credentials,
};
use kovan_iptv::xtream::{
    parse_categories, parse_live_streams, parse_series_info, parse_series_items, parse_short_epg,
    parse_vod_info, parse_vod_streams,
};
use std::collections::HashSet;

#[test]
fn turkish_search_normalization_matches_diacritics_and_ascii() {
    assert_eq!(normalize_search_text("ÇUKUR"), "cukur");
    assert_eq!(normalize_search_text("Çukur"), "cukur");
    assert_eq!(normalize_search_text("İSTANBUL   IĞDIR"), "istanbul igdir");
    assert_eq!(normalize_search_text("Şanlıurfa ÖĞÜT"), "sanliurfa ogut");
    assert_eq!(normalize_search_text("GİBİ"), normalize_search_text("gibi"));
    assert_eq!(
        normalize_search_text("beIN Sports 1 HD"),
        normalize_search_text("BEİN SPORTS 1 HD")
    );
}

#[test]
fn server_url_normalization_and_m3u_credential_extraction() {
    assert_eq!(
        normalize_server_url("iptv.example.com:8080/"),
        "http://iptv.example.com:8080"
    );
    assert_eq!(
        normalize_server_url("https://tv.demo.net/player_api.php?username=a&password=b"),
        "https://tv.demo.net"
    );

    let (srv, user, pass) = parse_m3u_credentials(
        "http://myserver.tv:8080/get.php?username=serbay99&password=secret123&type=m3u_plus&output=ts",
    )
    .expect("should parse M3U URL");
    assert_eq!(srv, "http://myserver.tv:8080");
    assert_eq!(user, "serbay99");
    assert_eq!(pass, "secret123");

    assert!(parse_m3u_credentials("http://myserver.tv:8080").is_none());
}

#[test]
fn quality_badge_and_year_extraction() {
    assert_eq!(
        detect_quality_badge("TR: TRT 1 - QHD"),
        Some("QHD".to_string())
    );
    assert_eq!(
        detect_quality_badge("TR: TRT 1 4K UHD"),
        Some("4K".to_string())
    );
    assert_eq!(
        detect_quality_badge("beIN Sports 1 FHD"),
        Some("FHD".to_string())
    );
    assert_eq!(
        detect_quality_badge("Show TV HEVC"),
        Some("HEVC".to_string())
    );
    assert_eq!(
        extract_year("Oppenheimer (2023) 1080p"),
        Some("2023".to_string())
    );
    assert_eq!(parse_duration_secs("01:54:23"), Some(6863.0));
    assert_eq!(parse_duration_secs("45:10"), Some(2710.0));
}

#[test]
fn messy_php_xtream_categories_and_live_streams_parse_cleanly() {
    // PHP empty object `{}` or `false` or associative map `{"0": ...}`
    assert!(parse_categories(1, ContentKind::Live, "{}")
        .unwrap()
        .is_empty());
    assert!(parse_categories(1, ContentKind::Live, "false")
        .unwrap()
        .is_empty());
    assert!(parse_categories(1, ContentKind::Live, "null")
        .unwrap()
        .is_empty());

    let map_cats = r#"{
        "0": {"category_id": 10, "category_name": "TR: Ulusal", "parent_id": "0"},
        "1": {"category_id": "20", "category_name": "ADULT +18", "parent_id": null}
    }"#;
    let cats = parse_categories(1, ContentKind::Live, map_cats).unwrap();
    assert_eq!(cats.len(), 2);

    // Mixed string/number/null fields in live streams
    let messy_live = r#"[
        {
            "num": "1",
            "name": "TRT 1 FHD",
            "stream_id": "1001",
            "stream_icon": null,
            "epg_channel_id": "trt1.tr",
            "added": "1700000000",
            "is_adult": "0",
            "category_id": 10,
            "tv_archive": 1,
            "tv_archive_duration": "7"
        },
        {
            "num": 2,
            "name": "Test Kanal",
            "stream_id": 1002,
            "stream_icon": "http://img/2.png",
            "epg_channel_id": "",
            "added": null,
            "is_adult": false,
            "category_id": "20",
            "tv_archive": "0",
            "tv_archive_duration": ""
        }
    ]"#;
    let mut adult_cats = HashSet::new();
    adult_cats.insert("20".to_string());
    let streams = parse_live_streams(1, messy_live, &adult_cats).unwrap();
    assert_eq!(streams.len(), 2);
    assert_eq!(streams[0].stream_id, 1001);
    assert_eq!(streams[0].quality_badge.as_deref(), Some("FHD"));
    assert!(streams[0].tv_archive);
    assert!(!streams[0].is_adult);
    assert!(streams[1].is_adult);
}

#[test]
fn messy_vod_and_series_info_handle_empty_info_array_and_array_episodes() {
    // PHP returns `"info": []` when metadata is missing!
    let vod_empty_info =
        r#"{"info": [], "movie_data": {"name": "Kurtlar Vadisi", "container_extension": "mkv"}}"#;
    let vd = parse_vod_info(55, vod_empty_info).unwrap();
    assert_eq!(vd.name, "Kurtlar Vadisi");
    assert_eq!(vd.container_extension, "mkv");

    // `backdrop_path` as single string vs array
    let vod_str_backdrop = r#"{
        "info": {
            "name": "G.O.R.A.",
            "plot": "Uzaylılar tarafından kaçırılan Arif...",
            "rating": 8.0,
            "duration": "02:07:00",
            "backdrop_path": "https://cdn.example/gora.jpg"
        },
        "movie_data": {"container_extension": "mp4"}
    }"#;
    let vd2 = parse_vod_info(56, vod_str_backdrop).unwrap();
    assert_eq!(vd2.backdrop_paths, vec!["https://cdn.example/gora.jpg"]);
    assert_eq!(vd2.duration_secs, 7620.0);

    // Series `episodes` as PHP array-of-arrays instead of map!
    let series_array_eps = r#"{
        "seasons": [],
        "info": {"name": "Gibi", "backdrop_path": ["https://img/gibi.jpg"], "rating": "9.1"},
        "episodes": [
            [
                {"id": "9001", "episode_num": "1", "season": "1", "title": "Kokariç", "container_extension": "mp4", "info": []},
                {"id": 9002, "episode_num": 2, "season": 1, "title": "Vücutçu Yalçın", "container_extension": "mkv", "info": {"duration": "32:10"}}
            ],
            [
                {"id": 9003, "episode_num": 1, "season": 2, "title": "Vücutçu 2", "container_extension": "mp4", "info": null}
            ]
        ]
    }"#;
    let sd = parse_series_info(77, series_array_eps).unwrap();
    assert_eq!(sd.name, "Gibi");
    assert_eq!(sd.episodes_by_season.len(), 2);
    assert_eq!(sd.episodes_by_season[&1].len(), 2);
    assert_eq!(sd.episodes_by_season[&2].len(), 1);
    assert_eq!(sd.episodes_by_season[&1][1].duration_secs, 1930.0);

    // Series list with mixed types
    let series_list_raw = r#"[{"num":"1","name":"Çukur","series_id":"404","rating":8.4,"rating_5based":"4.2","backdrop_path":"https://a/b.jpg"}]"#;
    let series_list = parse_series_items(1, series_list_raw, &HashSet::new()).unwrap();
    assert_eq!(series_list.len(), 1);
    assert_eq!(series_list[0].search_key, "cukur");

    // VOD list with missing container_extension defaults to mp4
    let vod_list_raw = r#"[{"num":1,"name":"Issız Adam (2008)","stream_id":303,"rating":"7.1","rating_5based":3.5,"container_extension":""}]"#;
    let vod_list = parse_vod_streams(1, vod_list_raw, &HashSet::new()).unwrap();
    assert_eq!(vod_list[0].container_extension, "mp4");
    assert_eq!(vod_list[0].year.as_deref(), Some("2008"));
}

#[test]
fn base64_and_plaintext_epg_decoding() {
    let b64_title = STANDARD.encode("Ana Haber Bülteni");
    let b64_desc = STANDARD.encode("Günün öne çıkan gelişmeleri ve son dakika haberleri.");
    let raw = format!(
        r#"{{"epg_listings": [
            {{"id": "1", "epg_id": "10", "title": "{b64_title}", "description": "{b64_desc}", "lang": "tr", "start_timestamp": "1760000000", "stop_timestamp": 1760003600, "has_archive": "1"}},
            {{"id": "2", "epg_id": "10", "title": "Spor Gecesi Canlı", "description": "Maç özetleri", "lang": "tr", "start_timestamp": 1760003600, "stop_timestamp": 1760007200, "has_archive": 0}}
        ]}}"#
    );
    let entries = parse_short_epg(&raw).unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].title, "Ana Haber Bülteni");
    assert!(entries[0].description.contains("Günün öne çıkan"));
    assert!(entries[0].has_archive);
    assert_eq!(entries[1].title, "Spor Gecesi Canlı");
    assert_eq!(decode_epg_text("Normal Metin 123"), "Normal Metin 123");
}

#[test]
fn real_xui_duplicate_release_date_and_camelcase_fields_parse_all_series() {
    // Exact payload shape emitted by real XUI.ONE panels containing BOTH release_date AND releaseDate!
    let real_series_json = r#"[
        {
            "num": 1,
            "name": "Secret Service (2026) TRSUB.",
            "title": "Secret Service (2026) TRSUB.",
            "year": "2026",
            "stream_type": "series",
            "series_id": 42360,
            "cover": "https://image.tmdb.org/t/p/w600_and_h900_bestv2/f7tksydd.jpg",
            "plot": "",
            "cast": "Gemma Arterton, Rafe Spall",
            "director": "Tom Bradby",
            "genre": "Dram",
            "release_date": "2026-04-27",
            "releaseDate": "2026-04-27",
            "last_modified": "1797234101",
            "rating": "7",
            "rating_5based": 3.5,
            "backdrop_path": ["https://image.tmdb.org/t/p/w1280/z5v.jpg"],
            "youtube_trailer": "",
            "episode_run_time": "0",
            "category_id": "311",
            "category_ids": [311]
        }
    ]"#;
    let items = parse_series_items(1, real_series_json, &HashSet::new()).unwrap();
    assert_eq!(
        items.len(),
        1,
        "Must not drop items with duplicate release_date/releaseDate"
    );
    assert_eq!(items[0].series_id, 42360);
    assert_eq!(items[0].release_date, "2026-04-27");

    let real_series_info = r#"{
        "seasons": [],
        "info": {
            "name": "Secret Service (2026) TRSUB.",
            "title": "Secret Service (2026) TRSUB.",
            "release_date": "2026-04-27",
            "releaseDate": "2026-04-27",
            "rating": "7",
            "backdrop_path": []
        },
        "episodes": {
            "1": [
                {
                    "id": "2078127",
                    "episode_num": 1,
                    "title": "Secret Service - S01E01",
                    "container_extension": "mkv",
                    "season": 1,
                    "info": {"duration_secs": 2835, "duration": "00:47:15"}
                }
            ]
        }
    }"#;
    let details = parse_series_info(42360, real_series_info).unwrap();
    assert_eq!(details.name, "Secret Service (2026) TRSUB.");
    assert_eq!(details.release_date, "2026-04-27");
    assert_eq!(details.episodes_by_season[&1][0].id, 2078127);
}

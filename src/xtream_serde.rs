use serde::de::{self, DeserializeOwned, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;
use std::fmt;
use std::marker::PhantomData;

/// Deserializes string, integer, float, bool, or null into a `String`.
pub fn de_str_loose<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    struct LooseStrVisitor;
    impl<'de> Visitor<'de> for LooseStrVisitor {
        type Value = String;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("string, number, bool, or null")
        }

        fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
            Ok(v.to_string())
        }

        fn visit_string<E>(self, v: String) -> Result<Self::Value, E> {
            Ok(v)
        }

        fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E> {
            Ok(v.to_string())
        }

        fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> {
            Ok(v.to_string())
        }

        fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E> {
            Ok(v.to_string())
        }

        fn visit_bool<E>(self, v: bool) -> Result<Self::Value, E> {
            Ok(if v { "1" } else { "0" }.to_string())
        }

        fn visit_unit<E>(self) -> Result<Self::Value, E> {
            Ok(String::new())
        }

        fn visit_none<E>(self) -> Result<Self::Value, E> {
            Ok(String::new())
        }

        fn visit_some<D2>(self, d: D2) -> Result<Self::Value, D2::Error>
        where
            D2: Deserializer<'de>,
        {
            d.deserialize_any(self)
        }

        fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
        where
            A: SeqAccess<'de>,
        {
            while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
            Ok(String::new())
        }

        fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
        where
            A: MapAccess<'de>,
        {
            while map
                .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
                .is_some()
            {}
            Ok(String::new())
        }
    }

    deserializer.deserialize_any(LooseStrVisitor)
}

/// Deserializes string, int, float, or null into `i64` (defaulting to 0 on empty/null/invalid).
pub fn de_i64_loose<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(de_opt_i64_loose(deserializer)?.unwrap_or(0))
}

/// Deserializes string, int, float, or null into `Option<i64>`.
pub fn de_opt_i64_loose<'de, D>(deserializer: D) -> Result<Option<i64>, D::Error>
where
    D: Deserializer<'de>,
{
    struct LooseI64Visitor;
    impl<'de> Visitor<'de> for LooseI64Visitor {
        type Value = Option<i64>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("integer, numeric string, or null")
        }

        fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E> {
            Ok(Some(v))
        }

        fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> {
            Ok(i64::try_from(v).ok())
        }

        fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E> {
            Ok(Some(v.round() as i64))
        }

        fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
            let t = v.trim();
            if t.is_empty() {
                return Ok(None);
            }
            if let Ok(i) = t.parse::<i64>() {
                return Ok(Some(i));
            }
            if let Ok(f) = t.parse::<f64>() {
                return Ok(Some(f.round() as i64));
            }
            Ok(None)
        }

        fn visit_bool<E>(self, v: bool) -> Result<Self::Value, E> {
            Ok(Some(if v { 1 } else { 0 }))
        }

        fn visit_unit<E>(self) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_none<E>(self) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_some<D2>(self, d: D2) -> Result<Self::Value, D2::Error>
        where
            D2: Deserializer<'de>,
        {
            d.deserialize_any(self)
        }
    }

    deserializer.deserialize_any(LooseI64Visitor)
}

/// Deserializes string, int, float, or null into `f64` (default 0.0).
pub fn de_f64_loose<'de, D>(deserializer: D) -> Result<f64, D::Error>
where
    D: Deserializer<'de>,
{
    struct LooseF64Visitor;
    impl<'de> Visitor<'de> for LooseF64Visitor {
        type Value = f64;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("float, numeric string, or null")
        }

        fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E> {
            Ok(if v.is_finite() { v } else { 0.0 })
        }

        fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E> {
            Ok(v as f64)
        }

        fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> {
            Ok(v as f64)
        }

        fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
            let t = v.trim().replace(',', ".");
            Ok(t.parse::<f64>()
                .ok()
                .filter(|x| x.is_finite())
                .unwrap_or(0.0))
        }

        fn visit_unit<E>(self) -> Result<Self::Value, E> {
            Ok(0.0)
        }

        fn visit_none<E>(self) -> Result<Self::Value, E> {
            Ok(0.0)
        }

        fn visit_some<D2>(self, d: D2) -> Result<Self::Value, D2::Error>
        where
            D2: Deserializer<'de>,
        {
            d.deserialize_any(self)
        }
    }

    deserializer.deserialize_any(LooseF64Visitor)
}

/// Deserializes bool, `"1"`/`"0"`, `"true"`/`"false"`, integer, or null into `bool`.
pub fn de_bool_loose<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: Deserializer<'de>,
{
    struct LooseBoolVisitor;
    impl<'de> Visitor<'de> for LooseBoolVisitor {
        type Value = bool;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("bool, 0/1, string, or null")
        }

        fn visit_bool<E>(self, v: bool) -> Result<Self::Value, E> {
            Ok(v)
        }

        fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E> {
            Ok(v != 0)
        }

        fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> {
            Ok(v != 0)
        }

        fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
            let t = v.trim().to_ascii_lowercase();
            Ok(matches!(t.as_str(), "1" | "true" | "yes" | "active"))
        }

        fn visit_unit<E>(self) -> Result<Self::Value, E> {
            Ok(false)
        }

        fn visit_none<E>(self) -> Result<Self::Value, E> {
            Ok(false)
        }

        fn visit_some<D2>(self, d: D2) -> Result<Self::Value, D2::Error>
        where
            D2: Deserializer<'de>,
        {
            d.deserialize_any(self)
        }
    }

    deserializer.deserialize_any(LooseBoolVisitor)
}

/// Deserializes a JSON array `[...]`, PHP associative array `{"0": ...}`, `{}`, `null`, or `false` into `Vec<T>`.
pub fn de_vec_or_map<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    struct VecOrMapVisitor<T>(PhantomData<T>);

    impl<'de, T: DeserializeOwned> Visitor<'de> for VecOrMapVisitor<T> {
        type Value = Vec<T>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("array, map of items, null, or false")
        }

        fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
        where
            A: SeqAccess<'de>,
        {
            let mut items = Vec::new();
            let mut logged_err = false;
            while let Some(raw) = seq.next_element::<Box<serde_json::value::RawValue>>()? {
                match serde_json::from_str::<T>(raw.get()) {
                    Ok(item) => items.push(item),
                    Err(e) => {
                        if !logged_err {
                            tracing::warn!(
                                "Xtream liste öğesi ayrıştırılamadı ({}): {e}",
                                std::any::type_name::<T>()
                            );
                            logged_err = true;
                        }
                    }
                }
            }
            Ok(items)
        }

        fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
        where
            A: MapAccess<'de>,
        {
            let mut items = Vec::new();
            let mut logged_err = false;
            while let Some((_k, raw)) =
                map.next_entry::<String, Box<serde_json::value::RawValue>>()?
            {
                match serde_json::from_str::<T>(raw.get()) {
                    Ok(item) => items.push(item),
                    Err(e) => {
                        if !logged_err {
                            tracing::warn!(
                                "Xtream map öğesi ayrıştırılamadı ({}): {e}",
                                std::any::type_name::<T>()
                            );
                            logged_err = true;
                        }
                    }
                }
            }
            Ok(items)
        }

        fn visit_bool<E>(self, _v: bool) -> Result<Self::Value, E> {
            Ok(Vec::new())
        }

        fn visit_unit<E>(self) -> Result<Self::Value, E> {
            Ok(Vec::new())
        }

        fn visit_none<E>(self) -> Result<Self::Value, E> {
            Ok(Vec::new())
        }

        fn visit_some<D2>(self, d: D2) -> Result<Self::Value, D2::Error>
        where
            D2: Deserializer<'de>,
        {
            d.deserialize_any(self)
        }
    }

    deserializer.deserialize_any(VecOrMapVisitor(PhantomData))
}

/// Parses a top-level JSON string that may be `[...]`, `{...}`, `null`, or `false` into `Vec<T>`.
pub fn parse_xtream_list<T: DeserializeOwned>(raw_json: &str) -> Result<Vec<T>, serde_json::Error> {
    #[derive(Deserialize)]
    #[serde(transparent)]
    struct Wrapper<T: DeserializeOwned>(#[serde(deserialize_with = "de_vec_or_map")] Vec<T>);

    let trimmed = raw_json.trim();
    if trimmed.is_empty() || trimmed == "null" || trimmed == "false" || trimmed == "{}" {
        return Ok(Vec::new());
    }
    serde_json::from_str::<Wrapper<T>>(trimmed).map(|w| w.0)
}

/// Deserializes `{...}` into `Some(T)`, while tolerating PHP's `"info": []`, `false`, or `null` as `None`.
pub fn de_opt_obj_or_empty_seq<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    match value {
        serde_json::Value::Object(map) if !map.is_empty() => {
            serde_json::from_value(serde_json::Value::Object(map))
                .map(Some)
                .map_err(de::Error::custom)
        }
        _ => Ok(None),
    }
}

/// Deserializes `backdrop_path` which can be `"https://..."`, `["https://..."]`, `""`, or `null`.
pub fn de_string_vec_loose<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    let mut out = Vec::new();
    match value {
        serde_json::Value::String(s) => {
            let t = s.trim();
            if !t.is_empty() {
                out.push(t.to_string());
            }
        }
        serde_json::Value::Array(arr) => {
            for v in arr {
                if let Some(s) = v.as_str() {
                    let t = s.trim();
                    if !t.is_empty() {
                        out.push(t.to_string());
                    }
                }
            }
        }
        _ => {}
    }
    Ok(out)
}

/// Deserializes Xtream `episodes` field which may be:
/// - `{"1": [Episode, ...], "2": [...]}` (map keyed by season string)
/// - `[[Episode, ...], [Episode, ...]]` (PHP sequential array of arrays)
/// - `[]`, `{}`, `null`, `false`
pub fn de_episodes_map<'de, D, T>(deserializer: D) -> Result<BTreeMap<u32, Vec<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    let mut result: BTreeMap<u32, Vec<T>> = BTreeMap::new();

    match value {
        serde_json::Value::Object(map) => {
            for (season_key, ep_val) in map {
                let season_num = season_key.trim().parse::<u32>().unwrap_or(1);
                let episodes = extract_episode_list::<T>(ep_val);
                if !episodes.is_empty() {
                    result.entry(season_num).or_default().extend(episodes);
                }
            }
        }
        serde_json::Value::Array(arr) => {
            for (idx, item) in arr.into_iter().enumerate() {
                match item {
                    serde_json::Value::Array(_) | serde_json::Value::Object(_) => {
                        let episodes = extract_episode_list::<T>(item.clone());
                        if !episodes.is_empty() {
                            let season_num = (idx as u32) + 1;
                            result.entry(season_num).or_default().extend(episodes);
                        } else if let Ok(single) = serde_json::from_value::<T>(item) {
                            result.entry(1).or_default().push(single);
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }

    Ok(result)
}

fn extract_episode_list<T: DeserializeOwned>(value: serde_json::Value) -> Vec<T> {
    let mut out = Vec::new();
    match value {
        serde_json::Value::Array(arr) => {
            for v in arr {
                if let Ok(ep) = serde_json::from_value::<T>(v) {
                    out.push(ep);
                }
            }
        }
        serde_json::Value::Object(map) => {
            // Could be a map of episode_id -> Episode, or a single Episode object
            let mut from_map = Vec::new();
            let mut all_children_objects = !map.is_empty();
            for (_k, v) in &map {
                if !v.is_object() {
                    all_children_objects = false;
                    break;
                }
            }
            if all_children_objects {
                for (_k, v) in map {
                    if let Ok(ep) = serde_json::from_value::<T>(v) {
                        from_map.push(ep);
                    }
                }
            }
            if !from_map.is_empty() {
                out = from_map;
            }
        }
        _ => {}
    }
    out
}

//! Every payload captured from the running pod must parse into the typed
//! contract and serialize back to equal JSON — the wire stays compatible with
//! the Node server in both directions.
use serde_json::Value;
use vesper_types::*;

fn fixture(id: &str) -> Value {
    let p = format!(
        "{}/../../fixtures/live/{id}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

/// JSON `20` and `20.0` are the same number on the wire.
fn norm(v: Value) -> Value {
    match v {
        Value::Number(n) => serde_json::json!(n.as_f64().unwrap()),
        Value::Array(a) => Value::Array(a.into_iter().map(norm).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, norm(v))).collect()),
        o => o,
    }
}

fn roundtrip<P>(id: &str)
where
    P: serde::Serialize + serde::de::DeserializeOwned,
{
    let raw = fixture(id);
    let typed: WidgetData<P> =
        serde_json::from_value(raw.clone()).unwrap_or_else(|e| panic!("{id}: {e}"));
    assert_eq!(
        norm(serde_json::to_value(&typed).unwrap()),
        norm(raw),
        "{id} round trip"
    );
}

/// Leave `keys` out of every object in `v`, at any depth.
fn without(v: Value, keys: &[&str]) -> Value {
    match v {
        Value::Array(a) => Value::Array(a.into_iter().map(|x| without(x, keys)).collect()),
        Value::Object(o) => Value::Object(
            o.into_iter()
                .filter(|(k, _)| !keys.contains(&k.as_str()))
                .map(|(k, x)| (k, without(x, keys)))
                .collect(),
        ),
        o => o,
    }
}

/// The captured clock has the NYSE session fields retired on 2026-12-06: it still parses (a
/// hub one release behind sends them) and round-trips without them.
#[test]
fn clock_roundtrips() {
    let raw = fixture("clock");
    let typed: WidgetData<ClockPayload> = serde_json::from_value(raw.clone()).unwrap();
    assert_eq!(
        norm(serde_json::to_value(&typed).unwrap()),
        norm(without(raw, &["session", "minutesUntilClose"])),
    );
}
#[test]
fn host_roundtrips() {
    roundtrip::<HostPayload>("host");
}
#[test]
fn weather_roundtrips() {
    roundtrip::<WeatherPayload>("weather");
}
#[test]
fn prayer_roundtrips() {
    roundtrip::<PrayerPayload>("prayer");
}
#[test]
fn events_roundtrips() {
    roundtrip::<EventsPayload>("events");
}
#[test]
fn markets_roundtrips() {
    roundtrip::<MarketsPayload>("markets");
}
#[test]
fn homelab_roundtrips() {
    roundtrip::<HomelabPayload>("homelab");
    // Without the Proxmox placeholder it still reads.
    let mut raw = fixture("homelab");
    raw["payload"].as_object_mut().unwrap().remove("proxmox");
    let typed: WidgetData<HomelabPayload> = serde_json::from_value(raw).unwrap();
    assert_eq!(typed.payload.proxmox, None);
}

#[test]
fn cluster_roundtrips() {
    roundtrip::<ClusterPayload>("cluster");
}

#[test]
fn failed_widget_has_null_payload_and_epoch() {
    let w = WidgetData::<serde_json::Value>::failed("weather", "Open-Meteo", None, "timeout");
    assert!(!w.ok && w.stale);
    assert_eq!(w.updated_at, "1970-01-01T00:00:00.000Z");
    assert_eq!(w.payload, Value::Null);
}

#[test]
fn widget_set_picks_typed_payloads_and_ignores_unknown() {
    let all: Vec<Value> = [
        "clock", "host", "weather", "prayer", "events", "markets", "homelab",
    ]
    .iter()
    .map(|i| fixture(i))
    .collect();
    let mut set = WidgetSet::from_json(&Value::Array(all));
    assert!(set.weather.is_some() && set.prayer.is_some() && set.events.is_some());
    assert!(set.host.is_some() && set.homelab.is_some() && set.markets.is_some());
    set.merge_json(&serde_json::json!([{"id":"mystery","ok":true,"updatedAt":"x","source":"s","stale":false,"payload":{}}]));
    assert!(set.weather.is_some());
}

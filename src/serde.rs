//! Custom serializers and deserializers for the JSON conventions used by the
//! Centreon API: RFC3339/ISO8601 datetime strings, empty strings representing
//! missing values, and 0/1 integer (or `"0"`/`"1"` string) activate flags
//! representing booleans

use serde::Deserialize as _;
use time::format_description::well_known::{Iso8601, Rfc3339};

/// parse a Centreon datetime string, trying RFC3339 first and falling back to
/// ISO8601
fn parse_centreon_timestamp<E>(s: &str) -> Result<time::OffsetDateTime, E>
where
    E: serde::de::Error,
{
    time::OffsetDateTime::parse(s, &Rfc3339)
        .or_else(|_| time::OffsetDateTime::parse(s, &Iso8601::DEFAULT))
        .map_err(serde::de::Error::custom)
}

/// deserialize an RFC3339/ISO8601 datetime string as a [time::OffsetDateTime]
///
/// # Errors
///
/// returns an error if the value can not be parsed as a String or if the
/// String can not be parsed as either an RFC3339 or an ISO8601 datetime
pub fn deserialize_centreon_timestamp<'de, D>(
    deserializer: D,
) -> Result<time::OffsetDateTime, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let s: String = String::deserialize(deserializer)?;
    parse_centreon_timestamp(&s)
}

/// serialize a [time::OffsetDateTime] as an RFC3339 datetime string
///
/// # Errors
///
/// returns an error if the datetime can not be formatted as RFC3339
/// (e.g. a year outside the range 0..=9999)
pub fn serialize_centreon_timestamp<S>(
    v: &time::OffsetDateTime,
    serializer: S,
) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    let s = v.format(&Rfc3339).map_err(serde::ser::Error::custom)?;
    <String as serde::Serialize>::serialize(&s, serializer)
}

/// deserialize an optional RFC3339/ISO8601 datetime string as an
/// `Option<time::OffsetDateTime>` where both null and an empty string
/// represent None
///
/// # Errors
///
/// returns an error if the value can not be interpreted as null or a String
/// or if a non-empty String can not be parsed as either an RFC3339 or an
/// ISO8601 datetime
pub fn deserialize_optional_centreon_timestamp<'de, D>(
    deserializer: D,
) -> Result<Option<time::OffsetDateTime>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let s: Option<String> = Option::deserialize(deserializer)?;

    if let Some(s) = s {
        if s.is_empty() {
            Ok(None)
        } else {
            Ok(Some(parse_centreon_timestamp(&s)?))
        }
    } else {
        Ok(None)
    }
}

/// serialize an `Option<time::OffsetDateTime>` as an RFC3339 datetime string
/// in the Some case and as null in the None case
///
/// # Errors
///
/// returns an error if the datetime can not be formatted as RFC3339
/// (e.g. a year outside the range 0..=9999)
pub fn serialize_optional_centreon_timestamp<S>(
    v: &Option<time::OffsetDateTime>,
    serializer: S,
) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    let mut s: Option<String> = None;
    if let Some(v) = v {
        s = Some(v.format(&Rfc3339).map_err(serde::ser::Error::custom)?);
    }
    <Option<String> as serde::Serialize>::serialize(&s, serializer)
}

/// deserialize an optional String where None is represented as
/// an empty string
///
/// # Errors
///
/// returns an error if the value can not be interpreted as null or a String
pub fn deserialize_empty_string_or_string<'de, D>(
    deserializer: D,
) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let s: Option<String> = Option::deserialize(deserializer)?;

    if let Some(s) = s {
        if s.is_empty() { Ok(None) } else { Ok(Some(s)) }
    } else {
        Ok(None)
    }
}

/// serialize an `Option<String>` as an empty string in the None case and
/// normally otherwise
///
/// # Errors
///
/// this should not return any errors
pub fn serialize_none_as_empty_string<S>(
    v: &Option<String>,
    serializer: S,
) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    let mut s = &"".to_string();
    if let Some(v) = v {
        s = v;
    }
    <String as serde::Serialize>::serialize(s, serializer)
}

/// deserialize an optional value with a FromStr implementation where None is
/// represented as an empty string
///
/// # Errors
///
/// returns an error if the value can not be interpreted as null or a String
/// or if a non-empty String can not be parsed as a T
pub fn deserialize_empty_string_or_parse<'de, T, D>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: std::str::FromStr,
    T::Err: std::fmt::Display,
{
    let s: Option<String> = Option::deserialize(deserializer)?;

    if let Some(s) = s {
        if s.is_empty() {
            Ok(None)
        } else {
            Ok(Some(s.parse().map_err(serde::de::Error::custom)?))
        }
    } else {
        Ok(None)
    }
}

/// serialize an optional value with a ToString implementation where None is
/// represented as an empty string
///
/// # Errors
///
/// this should not return any errors
pub fn serialize_none_as_empty_string_or_to_string<T, S>(
    v: &Option<T>,
    serializer: S,
) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
    T: std::string::ToString,
{
    let mut s = "".to_string();
    if let Some(v) = v {
        s = v.to_string();
    }
    <String as serde::Serialize>::serialize(&s, serializer)
}

/// the raw representations Centreon uses for boolean activate flags
#[derive(serde::Deserialize)]
#[serde(untagged)]
enum RawIntBool {
    /// an actual JSON boolean
    Bool(bool),
    /// an integer flag, 0 for false and 1 for true
    Int(i64),
    /// a string flag, "0" for false and "1" for true
    Str(String),
}

/// convert a raw Centreon activate flag value to a bool
fn int_bool_from_raw<E>(raw: RawIntBool) -> Result<bool, E>
where
    E: serde::de::Error,
{
    match raw {
        RawIntBool::Bool(b) => Ok(b),
        RawIntBool::Int(0) => Ok(false),
        RawIntBool::Int(1) => Ok(true),
        RawIntBool::Int(i) => Err(serde::de::Error::custom(format!(
            "expected 0 or 1 for boolean flag, got {i}"
        ))),
        RawIntBool::Str(s) => match s.as_str() {
            "0" => Ok(false),
            "1" => Ok(true),
            _ => Err(serde::de::Error::custom(format!(
                "expected \"0\" or \"1\" for boolean flag, got \"{s}\""
            ))),
        },
    }
}

/// deserialize a Centreon 0/1 activate flag as a bool, accepting an actual
/// boolean, the integers 0 and 1 and the strings "0" and "1"
///
/// # Errors
///
/// returns an error if the value is not a boolean, 0, 1, "0" or "1"
pub fn deserialize_int_bool<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = RawIntBool::deserialize(deserializer)?;
    int_bool_from_raw(raw)
}

/// serialize a bool as a Centreon 0/1 activate flag integer
///
/// # Errors
///
/// this should not return any errors
pub fn serialize_bool_as_int<S>(v: &bool, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    let i: i64 = if *v { 1 } else { 0 };
    <i64 as serde::Serialize>::serialize(&i, serializer)
}

/// deserialize an optional Centreon 0/1 activate flag as an `Option<bool>`
/// where null is None, accepting an actual boolean, the integers 0 and 1 and
/// the strings "0" and "1"
///
/// # Errors
///
/// returns an error if the value is not null, a boolean, 0, 1, "0" or "1"
pub fn deserialize_optional_int_bool<'de, D>(deserializer: D) -> Result<Option<bool>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw: Option<RawIntBool> = Option::deserialize(deserializer)?;

    if let Some(raw) = raw {
        Ok(Some(int_bool_from_raw(raw)?))
    } else {
        Ok(None)
    }
}

/// serialize an `Option<bool>` as a Centreon 0/1 activate flag integer in the
/// Some case and as null in the None case
///
/// # Errors
///
/// this should not return any errors
pub fn serialize_optional_bool_as_int<S>(v: &Option<bool>, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    let mut i: Option<i64> = None;
    if let Some(v) = v {
        i = Some(if *v { 1 } else { 0 });
    }
    <Option<i64> as serde::Serialize>::serialize(&i, serializer)
}

#[cfg(test)]
mod test {
    use pretty_assertions::assert_eq;
    use std::error::Error;
    use time::macros::datetime;

    /// wrapper struct to test the mandatory timestamp helpers
    #[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    struct Timestamp {
        /// the timestamp under test
        #[serde(
            deserialize_with = "super::deserialize_centreon_timestamp",
            serialize_with = "super::serialize_centreon_timestamp"
        )]
        value: time::OffsetDateTime,
    }

    /// wrapper struct to test the optional timestamp helpers
    #[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    struct OptionalTimestamp {
        /// the optional timestamp under test
        #[serde(
            deserialize_with = "super::deserialize_optional_centreon_timestamp",
            serialize_with = "super::serialize_optional_centreon_timestamp"
        )]
        value: Option<time::OffsetDateTime>,
    }

    /// wrapper struct to test the empty-string-as-None String helpers
    #[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    struct OptionalString {
        /// the optional string under test
        #[serde(
            deserialize_with = "super::deserialize_empty_string_or_string",
            serialize_with = "super::serialize_none_as_empty_string"
        )]
        value: Option<String>,
    }

    /// wrapper struct to test the empty-string-as-None parse helpers
    #[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    struct OptionalParsed {
        /// the optional parsed value under test
        #[serde(
            deserialize_with = "super::deserialize_empty_string_or_parse",
            serialize_with = "super::serialize_none_as_empty_string_or_to_string"
        )]
        value: Option<u64>,
    }

    /// wrapper struct to test the mandatory int-bool helpers
    #[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    struct IntBool {
        /// the boolean flag under test
        #[serde(
            deserialize_with = "super::deserialize_int_bool",
            serialize_with = "super::serialize_bool_as_int"
        )]
        value: bool,
    }

    /// wrapper struct to test the optional int-bool helpers
    #[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    struct OptionalIntBool {
        /// the optional boolean flag under test
        #[serde(
            deserialize_with = "super::deserialize_optional_int_bool",
            serialize_with = "super::serialize_optional_bool_as_int"
        )]
        value: Option<bool>,
    }

    #[test]
    fn test_deserialize_rfc3339_timestamp() -> Result<(), Box<dyn Error>> {
        let parsed: Timestamp = serde_json::from_str(r#"{"value":"2024-01-15T10:30:00+01:00"}"#)?;
        assert_eq!(
            parsed,
            Timestamp {
                value: datetime!(2024-01-15 10:30:00 +01:00),
            }
        );
        Ok(())
    }

    #[test]
    fn test_deserialize_utc_timestamp() -> Result<(), Box<dyn Error>> {
        let parsed: Timestamp = serde_json::from_str(r#"{"value":"2024-01-15T09:30:00Z"}"#)?;
        assert_eq!(
            parsed,
            Timestamp {
                value: datetime!(2024-01-15 09:30:00 UTC),
            }
        );
        Ok(())
    }

    #[test]
    fn test_serialize_timestamp() -> Result<(), Box<dyn Error>> {
        let serialized = serde_json::to_string(&Timestamp {
            value: datetime!(2024-01-15 10:30:00 +01:00),
        })?;
        assert_eq!(serialized, r#"{"value":"2024-01-15T10:30:00+01:00"}"#);
        Ok(())
    }

    #[test]
    fn test_deserialize_invalid_timestamp_fails() {
        let result: Result<Timestamp, _> = serde_json::from_str(r#"{"value":"not a timestamp"}"#);
        assert!(result.is_err(), "invalid timestamp should fail to parse");
    }

    #[test]
    fn test_deserialize_optional_timestamp_null() -> Result<(), Box<dyn Error>> {
        let parsed: OptionalTimestamp = serde_json::from_str(r#"{"value":null}"#)?;
        assert_eq!(parsed, OptionalTimestamp { value: None });
        Ok(())
    }

    #[test]
    fn test_deserialize_optional_timestamp_empty_string() -> Result<(), Box<dyn Error>> {
        let parsed: OptionalTimestamp = serde_json::from_str(r#"{"value":""}"#)?;
        assert_eq!(parsed, OptionalTimestamp { value: None });
        Ok(())
    }

    #[test]
    fn test_optional_timestamp_round_trip() -> Result<(), Box<dyn Error>> {
        let value = OptionalTimestamp {
            value: Some(datetime!(2024-01-15 09:30:00 UTC)),
        };
        let serialized = serde_json::to_string(&value)?;
        assert_eq!(serialized, r#"{"value":"2024-01-15T09:30:00Z"}"#);
        let parsed: OptionalTimestamp = serde_json::from_str(&serialized)?;
        assert_eq!(parsed, value);
        Ok(())
    }

    #[test]
    fn test_serialize_optional_timestamp_none_as_null() -> Result<(), Box<dyn Error>> {
        let serialized = serde_json::to_string(&OptionalTimestamp { value: None })?;
        assert_eq!(serialized, r#"{"value":null}"#);
        Ok(())
    }

    #[test]
    fn test_deserialize_empty_string_as_none() -> Result<(), Box<dyn Error>> {
        let parsed: OptionalString = serde_json::from_str(r#"{"value":""}"#)?;
        assert_eq!(parsed, OptionalString { value: None });
        Ok(())
    }

    #[test]
    fn test_deserialize_null_string_as_none() -> Result<(), Box<dyn Error>> {
        let parsed: OptionalString = serde_json::from_str(r#"{"value":null}"#)?;
        assert_eq!(parsed, OptionalString { value: None });
        Ok(())
    }

    #[test]
    fn test_string_round_trip() -> Result<(), Box<dyn Error>> {
        let value = OptionalString {
            value: Some("foo".to_string()),
        };
        let serialized = serde_json::to_string(&value)?;
        assert_eq!(serialized, r#"{"value":"foo"}"#);
        let parsed: OptionalString = serde_json::from_str(&serialized)?;
        assert_eq!(parsed, value);
        Ok(())
    }

    #[test]
    fn test_serialize_none_as_empty_string() -> Result<(), Box<dyn Error>> {
        let serialized = serde_json::to_string(&OptionalString { value: None })?;
        assert_eq!(serialized, r#"{"value":""}"#);
        Ok(())
    }

    #[test]
    fn test_parsed_round_trip() -> Result<(), Box<dyn Error>> {
        let value = OptionalParsed { value: Some(42) };
        let serialized = serde_json::to_string(&value)?;
        assert_eq!(serialized, r#"{"value":"42"}"#);
        let parsed: OptionalParsed = serde_json::from_str(&serialized)?;
        assert_eq!(parsed, value);
        Ok(())
    }

    #[test]
    fn test_deserialize_empty_string_as_none_parsed() -> Result<(), Box<dyn Error>> {
        let parsed: OptionalParsed = serde_json::from_str(r#"{"value":""}"#)?;
        assert_eq!(parsed, OptionalParsed { value: None });
        Ok(())
    }

    #[test]
    fn test_serialize_none_as_empty_string_parsed() -> Result<(), Box<dyn Error>> {
        let serialized = serde_json::to_string(&OptionalParsed { value: None })?;
        assert_eq!(serialized, r#"{"value":""}"#);
        Ok(())
    }

    #[test]
    fn test_deserialize_int_bool_from_int() -> Result<(), Box<dyn Error>> {
        let parsed: IntBool = serde_json::from_str(r#"{"value":1}"#)?;
        assert_eq!(parsed, IntBool { value: true });
        let parsed: IntBool = serde_json::from_str(r#"{"value":0}"#)?;
        assert_eq!(parsed, IntBool { value: false });
        Ok(())
    }

    #[test]
    fn test_deserialize_int_bool_from_string() -> Result<(), Box<dyn Error>> {
        let parsed: IntBool = serde_json::from_str(r#"{"value":"1"}"#)?;
        assert_eq!(parsed, IntBool { value: true });
        let parsed: IntBool = serde_json::from_str(r#"{"value":"0"}"#)?;
        assert_eq!(parsed, IntBool { value: false });
        Ok(())
    }

    #[test]
    fn test_deserialize_int_bool_from_bool() -> Result<(), Box<dyn Error>> {
        let parsed: IntBool = serde_json::from_str(r#"{"value":true}"#)?;
        assert_eq!(parsed, IntBool { value: true });
        Ok(())
    }

    #[test]
    fn test_deserialize_int_bool_invalid_fails() {
        let result: Result<IntBool, _> = serde_json::from_str(r#"{"value":2}"#);
        assert!(result.is_err(), "integer 2 should fail to parse as a bool");
        let result: Result<IntBool, _> = serde_json::from_str(r#"{"value":"yes"}"#);
        assert!(
            result.is_err(),
            "string \"yes\" should fail to parse as a bool"
        );
    }

    #[test]
    fn test_serialize_bool_as_int() -> Result<(), Box<dyn Error>> {
        let serialized = serde_json::to_string(&IntBool { value: true })?;
        assert_eq!(serialized, r#"{"value":1}"#);
        let serialized = serde_json::to_string(&IntBool { value: false })?;
        assert_eq!(serialized, r#"{"value":0}"#);
        Ok(())
    }

    #[test]
    fn test_optional_int_bool_round_trip() -> Result<(), Box<dyn Error>> {
        let value = OptionalIntBool { value: Some(true) };
        let serialized = serde_json::to_string(&value)?;
        assert_eq!(serialized, r#"{"value":1}"#);
        let parsed: OptionalIntBool = serde_json::from_str(&serialized)?;
        assert_eq!(parsed, value);
        Ok(())
    }

    #[test]
    fn test_optional_int_bool_null() -> Result<(), Box<dyn Error>> {
        let parsed: OptionalIntBool = serde_json::from_str(r#"{"value":null}"#)?;
        assert_eq!(parsed, OptionalIntBool { value: None });
        let serialized = serde_json::to_string(&OptionalIntBool { value: None })?;
        assert_eq!(serialized, r#"{"value":null}"#);
        Ok(())
    }
}

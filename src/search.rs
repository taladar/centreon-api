//! The search and sort DSL for the list endpoints of the Centreon REST API
//!
//! [Search] is a tree of `$and`/`$or` aggregations over field conditions
//! that serializes to the Centreon operator JSON, e.g.
//! `{"$and": [{"host.name": {"$eq": "srv1"}}, {"host.id": {"$gt": 5}}]}`,
//! and [SortBy] serializes to the `{"field": "ASC"}` JSON object Centreon
//! expects; both go URL-encoded into the `search=` and `sort_by=` query
//! parameters via their [ParamValue] implementations (a [SortBy] slice
//! merges into the single JSON object the `sort_by=` parameter expects)
//!
//! Field names are plain strings for now, typed per-endpoint search field
//! enums may be added later

use std::borrow::Cow;

use serde::ser::{Serialize, SerializeMap as _, Serializer};

use crate::api::ParamValue;

/// the comparison operator of a single [Search] condition
#[expect(
    clippy::module_name_repetitions,
    reason = "the type is re-exported at the crate root where a bare `Operator` would be unclear"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchOperator {
    /// the field is equal to the value (`$eq`)
    Equal,
    /// the field is not equal to the value (`$neq`)
    NotEqual,
    /// the field is less than the value (`$lt`)
    LessThan,
    /// the field is less than or equal to the value (`$le`)
    LessThanOrEqual,
    /// the field is greater than the value (`$gt`)
    GreaterThan,
    /// the field is greater than or equal to the value (`$ge`)
    GreaterThanOrEqual,
    /// the field matches the SQL LIKE pattern in the value, `%` matching
    /// any substring (`$lk`)
    Like,
    /// the field does not match the SQL LIKE pattern in the value (`$nk`)
    NotLike,
    /// the field is equal to one of the values in the value array (`$in`)
    In,
    /// the field is equal to none of the values in the value array (`$ni`)
    NotIn,
    /// the field matches the regular expression in the value (`$rg`)
    Regex,
}

impl SearchOperator {
    /// the name of the operator in the Centreon JSON search DSL
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Equal => "$eq",
            Self::NotEqual => "$neq",
            Self::LessThan => "$lt",
            Self::LessThanOrEqual => "$le",
            Self::GreaterThan => "$gt",
            Self::GreaterThanOrEqual => "$ge",
            Self::Like => "$lk",
            Self::NotLike => "$nk",
            Self::In => "$in",
            Self::NotIn => "$ni",
            Self::Regex => "$rg",
        }
    }
}

impl Serialize for SearchOperator {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

/// a search expression for the `search=` query parameter of the Centreon
/// list endpoints
///
/// ```
/// use centreon_api::search::Search;
///
/// let search = Search::and([
///     Search::equal("host.name", "srv1"),
///     Search::greater_than("host.id", 5),
/// ]);
/// assert_eq!(
///     serde_json::to_string(&search).unwrap(),
///     r#"{"$and":[{"host.name":{"$eq":"srv1"}},{"host.id":{"$gt":5}}]}"#,
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Search {
    /// all of the contained expressions must match (`$and`)
    And(Vec<Self>),
    /// at least one of the contained expressions must match (`$or`)
    Or(Vec<Self>),
    /// a single condition comparing a field to a value with one of the
    /// [SearchOperator]s
    Condition {
        /// the field to compare, e.g. `host.name`
        field: String,
        /// the comparison operator
        op: SearchOperator,
        /// the value to compare the field to
        value: serde_json::Value,
    },
}

impl Search {
    /// an `$and` aggregation, all of the given expressions must match
    #[must_use]
    pub fn and(expressions: impl IntoIterator<Item = Self>) -> Self {
        Self::And(expressions.into_iter().collect())
    }

    /// an `$or` aggregation, at least one of the given expressions must match
    #[must_use]
    pub fn or(expressions: impl IntoIterator<Item = Self>) -> Self {
        Self::Or(expressions.into_iter().collect())
    }

    /// a single condition comparing a field to a value with the given
    /// [SearchOperator]
    #[must_use]
    pub fn condition(
        field: impl Into<String>,
        op: SearchOperator,
        value: impl Into<serde_json::Value>,
    ) -> Self {
        Self::Condition {
            field: field.into(),
            op,
            value: value.into(),
        }
    }

    /// the field is equal to the value (`$eq`)
    #[must_use]
    pub fn equal(field: impl Into<String>, value: impl Into<serde_json::Value>) -> Self {
        Self::condition(field, SearchOperator::Equal, value)
    }

    /// the field is not equal to the value (`$neq`)
    #[must_use]
    pub fn not_equal(field: impl Into<String>, value: impl Into<serde_json::Value>) -> Self {
        Self::condition(field, SearchOperator::NotEqual, value)
    }

    /// the field is less than the value (`$lt`)
    #[must_use]
    pub fn less_than(field: impl Into<String>, value: impl Into<serde_json::Value>) -> Self {
        Self::condition(field, SearchOperator::LessThan, value)
    }

    /// the field is less than or equal to the value (`$le`)
    #[must_use]
    pub fn less_than_or_equal(
        field: impl Into<String>,
        value: impl Into<serde_json::Value>,
    ) -> Self {
        Self::condition(field, SearchOperator::LessThanOrEqual, value)
    }

    /// the field is greater than the value (`$gt`)
    #[must_use]
    pub fn greater_than(field: impl Into<String>, value: impl Into<serde_json::Value>) -> Self {
        Self::condition(field, SearchOperator::GreaterThan, value)
    }

    /// the field is greater than or equal to the value (`$ge`)
    #[must_use]
    pub fn greater_than_or_equal(
        field: impl Into<String>,
        value: impl Into<serde_json::Value>,
    ) -> Self {
        Self::condition(field, SearchOperator::GreaterThanOrEqual, value)
    }

    /// the field matches the SQL LIKE pattern, `%` matching any substring
    /// (`$lk`)
    #[must_use]
    pub fn like(field: impl Into<String>, pattern: impl Into<String>) -> Self {
        Self::condition(field, SearchOperator::Like, pattern.into())
    }

    /// the field does not match the SQL LIKE pattern, `%` matching any
    /// substring (`$nk`)
    #[must_use]
    pub fn not_like(field: impl Into<String>, pattern: impl Into<String>) -> Self {
        Self::condition(field, SearchOperator::NotLike, pattern.into())
    }

    /// the field is equal to one of the given values (`$in`)
    #[must_use]
    pub fn is_in(
        field: impl Into<String>,
        values: impl IntoIterator<Item = impl Into<serde_json::Value>>,
    ) -> Self {
        Self::condition(
            field,
            SearchOperator::In,
            serde_json::Value::Array(values.into_iter().map(Into::into).collect()),
        )
    }

    /// the field is equal to none of the given values (`$ni`)
    #[must_use]
    pub fn not_in(
        field: impl Into<String>,
        values: impl IntoIterator<Item = impl Into<serde_json::Value>>,
    ) -> Self {
        Self::condition(
            field,
            SearchOperator::NotIn,
            serde_json::Value::Array(values.into_iter().map(Into::into).collect()),
        )
    }

    /// the field matches the regular expression (`$rg`)
    #[must_use]
    pub fn regex(field: impl Into<String>, pattern: impl Into<String>) -> Self {
        Self::condition(field, SearchOperator::Regex, pattern.into())
    }
}

/// serialization helper for the inner `{"$op": value}` object of a
/// [Search::Condition]
struct OperatorValue<'a> {
    /// the comparison operator
    op: SearchOperator,
    /// the value to compare the field to
    value: &'a serde_json::Value,
}

impl Serialize for OperatorValue<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut map = serializer.serialize_map(Some(1))?;
        map.serialize_entry(self.op.as_str(), self.value)?;
        map.end()
    }
}

impl Serialize for Search {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut map = serializer.serialize_map(Some(1))?;
        match self {
            Self::And(expressions) => map.serialize_entry("$and", expressions)?,
            Self::Or(expressions) => map.serialize_entry("$or", expressions)?,
            Self::Condition { field, op, value } => {
                map.serialize_entry(field, &OperatorValue { op: *op, value })?;
            }
        }
        map.end()
    }
}

/// the sort direction of a [SortBy] entry
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    /// sort in ascending order (`ASC`)
    Ascending,
    /// sort in descending order (`DESC`)
    Descending,
}

impl SortOrder {
    /// the name of the sort direction in the Centreon JSON sort DSL
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ascending => "ASC",
            Self::Descending => "DESC",
        }
    }
}

impl Serialize for SortOrder {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

/// a single sort criterion for the `sort_by=` query parameter of the
/// Centreon list endpoints, serializing to `{"field": "ASC"}`
///
/// to sort by more than one field pass a slice of [SortBy] values as the
/// parameter value, which merges them into a single JSON object in slice
/// order
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SortBy {
    /// the field to sort by, e.g. `host.name`
    pub field: String,
    /// the sort direction
    pub order: SortOrder,
}

impl SortBy {
    /// sort by the given field in ascending order
    #[must_use]
    pub fn ascending(field: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            order: SortOrder::Ascending,
        }
    }

    /// sort by the given field in descending order
    #[must_use]
    pub fn descending(field: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            order: SortOrder::Descending,
        }
    }
}

impl Serialize for SortBy {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut map = serializer.serialize_map(Some(1))?;
        map.serialize_entry(&self.field, &self.order)?;
        map.end()
    }
}

/// serialization helper merging several [SortBy] entries into the single
/// JSON object the `sort_by=` query parameter expects, preserving the
/// slice order since it is the sort priority
struct MergedSortBy<'a>(
    /// the sort criteria in priority order
    &'a [SortBy],
);

impl Serialize for MergedSortBy<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for sort_by in self.0 {
            map.serialize_entry(&sort_by.field, &sort_by.order)?;
        }
        map.end()
    }
}

/// serialize one of the search/sort DSL types to the JSON string that goes
/// URL-encoded into a query parameter
#[expect(
    clippy::unwrap_used,
    reason = "serializing the search/sort DSL types to JSON can not fail since all JSON object keys involved are strings"
)]
fn to_json_param<T>(value: &T) -> String
where
    T: Serialize,
{
    serde_json::to_string(value).unwrap()
}

/// serialize a [Search] to its JSON representation for the `search=` query
/// parameter
impl ParamValue<'static> for Search {
    fn as_value(&self) -> Cow<'static, str> {
        to_json_param(self).into()
    }
}

/// serialize a [`&Search`](Search) to its JSON representation for the
/// `search=` query parameter
impl<'a> ParamValue<'a> for &'a Search {
    fn as_value(&self) -> Cow<'a, str> {
        to_json_param(*self).into()
    }
}

/// serialize a single [SortBy] to its JSON representation for the
/// `sort_by=` query parameter
impl ParamValue<'static> for SortBy {
    fn as_value(&self) -> Cow<'static, str> {
        to_json_param(self).into()
    }
}

/// serialize a single [`&SortBy`](SortBy) to its JSON representation for
/// the `sort_by=` query parameter
impl<'a> ParamValue<'a> for &'a SortBy {
    fn as_value(&self) -> Cow<'a, str> {
        to_json_param(*self).into()
    }
}

/// serialize a slice of [SortBy] entries merged into the single JSON
/// object the `sort_by=` query parameter expects, in slice order
impl<'a> ParamValue<'a> for &'a [SortBy] {
    fn as_value(&self) -> Cow<'a, str> {
        to_json_param(&MergedSortBy(self)).into()
    }
}

#[cfg(test)]
mod test {
    use super::{Search, SearchOperator, SortBy};
    use crate::api::{ParamValue as _, QueryParams};
    use pretty_assertions::assert_eq;
    use std::error::Error;

    #[test]
    fn test_operator_names() {
        assert_eq!(SearchOperator::Equal.as_str(), "$eq");
        assert_eq!(SearchOperator::NotEqual.as_str(), "$neq");
        assert_eq!(SearchOperator::LessThan.as_str(), "$lt");
        assert_eq!(SearchOperator::LessThanOrEqual.as_str(), "$le");
        assert_eq!(SearchOperator::GreaterThan.as_str(), "$gt");
        assert_eq!(SearchOperator::GreaterThanOrEqual.as_str(), "$ge");
        assert_eq!(SearchOperator::Like.as_str(), "$lk");
        assert_eq!(SearchOperator::NotLike.as_str(), "$nk");
        assert_eq!(SearchOperator::In.as_str(), "$in");
        assert_eq!(SearchOperator::NotIn.as_str(), "$ni");
        assert_eq!(SearchOperator::Regex.as_str(), "$rg");
    }

    #[test]
    fn test_serialize_condition() -> Result<(), Box<dyn Error>> {
        assert_eq!(
            serde_json::to_string(&Search::equal("host.name", "srv1"))?,
            r#"{"host.name":{"$eq":"srv1"}}"#,
        );
        assert_eq!(
            serde_json::to_string(&Search::equal("host.enabled", true))?,
            r#"{"host.enabled":{"$eq":true}}"#,
        );
        assert_eq!(
            serde_json::to_string(&Search::condition("host.id", SearchOperator::Equal, 42u64))?,
            r#"{"host.id":{"$eq":42}}"#,
        );
        Ok(())
    }

    #[test]
    fn test_serialize_nested_search() -> Result<(), Box<dyn Error>> {
        let search = Search::and([
            Search::or([
                Search::like("host.name", "%web%"),
                Search::regex("host.alias", "^db[0-9]+$"),
            ]),
            Search::is_in("host.id", [1u64, 2, 3]),
            Search::not_in("service.id", [4u64, 5]),
            Search::not_equal("host.state", 0),
            Search::less_than("host.last_check", 1_700_000_000u64),
            Search::less_than_or_equal("a", 1),
            Search::greater_than("b", 2),
            Search::greater_than_or_equal("c", 3),
            Search::not_like("d", "%x%"),
        ]);
        assert_eq!(
            serde_json::to_string(&search)?,
            concat!(
                r#"{"$and":[{"$or":[{"host.name":{"$lk":"%web%"}},"#,
                r#"{"host.alias":{"$rg":"^db[0-9]+$"}}]},"#,
                r#"{"host.id":{"$in":[1,2,3]}},"#,
                r#"{"service.id":{"$ni":[4,5]}},"#,
                r#"{"host.state":{"$neq":0}},"#,
                r#"{"host.last_check":{"$lt":1700000000}},"#,
                r#"{"a":{"$le":1}},"#,
                r#"{"b":{"$gt":2}},"#,
                r#"{"c":{"$ge":3}},"#,
                r#"{"d":{"$nk":"%x%"}}]}"#,
            ),
        );
        Ok(())
    }

    #[test]
    fn test_serialize_sort_by() -> Result<(), Box<dyn Error>> {
        assert_eq!(
            serde_json::to_string(&SortBy::ascending("host.name"))?,
            r#"{"host.name":"ASC"}"#,
        );
        assert_eq!(
            serde_json::to_string(&SortBy::descending("host.state"))?,
            r#"{"host.state":"DESC"}"#,
        );
        Ok(())
    }

    #[test]
    fn test_sort_by_slice_merges_in_order() {
        let sort = [
            SortBy::descending("host.state"),
            SortBy::ascending("host.name"),
        ];
        assert_eq!(
            sort.as_slice().as_value(),
            r#"{"host.state":"DESC","host.name":"ASC"}"#,
        );
    }

    #[test]
    fn test_param_values() {
        assert_eq!(Search::equal("a", "b").as_value(), r#"{"a":{"$eq":"b"}}"#,);
        assert_eq!(SortBy::ascending("a").as_value(), r#"{"a":"ASC"}"#);
    }

    #[test]
    fn test_url_encoding_in_query_params() -> Result<(), Box<dyn Error>> {
        let mut url = url::Url::parse("https://example.com/centreon/api/latest/monitoring/hosts")?;
        let search = Search::equal("a", "b");
        let sort = [SortBy::ascending("a")];
        let mut params = QueryParams::default();
        params.push("search", &search);
        params.push("sort_by", sort.as_slice());
        params.add_to_url(&mut url);
        assert_eq!(
            url.as_str(),
            concat!(
                "https://example.com/centreon/api/latest/monitoring/hosts",
                "?search=%7B%22a%22%3A%7B%22%24eq%22%3A%22b%22%7D%7D",
                "&sort_by=%7B%22a%22%3A%22ASC%22%7D",
            ),
        );
        Ok(())
    }
}

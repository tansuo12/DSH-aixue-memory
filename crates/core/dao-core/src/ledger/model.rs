// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.
// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.
//! Typed record models matching `dao-memory-store/src/contracts.ts`.
//!
//! Every record can be parsed from JSON (fixture / migration boundary) and
//! serialized back to JSON; `validate` round-trips through `from_json` so all
//! required fields, enums and length bounds are enforced in one place.

use serde_json::{Map, Value};

use super::error::{LedgerError, LedgerResult};

/// JavaScript-compatible string length (UTF-16 code units), matching zod bounds.
fn js_len(value: &str) -> usize {
    value.encode_utf16().count()
}

fn path_of(base: &str, key: &str) -> String {
    format!("{base}.{key}")
}

fn object<'a>(value: &'a Value, path: &str) -> LedgerResult<&'a Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| LedgerError::input_invalid(format!("{path} must be an object")))
}

fn need<'a>(object: &'a Map<String, Value>, key: &str, path: &str) -> LedgerResult<&'a Value> {
    object
        .get(key)
        .ok_or_else(|| LedgerError::input_invalid(format!("{path}.{key} is required")))
}

fn optional<'a>(object: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    object.get(key)
}

fn string_in(value: &Value, path: &str, min: usize, max: Option<usize>) -> LedgerResult<String> {
    let text = value
        .as_str()
        .ok_or_else(|| LedgerError::input_invalid(format!("{path} must be a string")))?;
    let len = js_len(text);
    if len < min {
        return Err(LedgerError::input_invalid(format!(
            "{path} must have length >= {min}"
        )));
    }
    if let Some(max) = max
        && len > max
    {
        return Err(LedgerError::input_invalid(format!(
            "{path} must have length <= {max}"
        )));
    }
    Ok(text.to_owned())
}

fn string_field(
    object: &Map<String, Value>,
    key: &str,
    path: &str,
    min: usize,
    max: Option<usize>,
) -> LedgerResult<String> {
    let value = need(object, key, path)?;
    string_in(value, &path_of(path, key), min, max)
}

fn opt_string_field(
    object: &Map<String, Value>,
    key: &str,
    path: &str,
    min: usize,
    max: Option<usize>,
) -> LedgerResult<Option<String>> {
    match optional(object, key) {
        None => Ok(None),
        Some(value) => Ok(Some(string_in(
            value,
            &path_of(path, key),
            min,
            max,
        )?)),
    }
}

fn number_in(value: &Value, path: &str) -> LedgerResult<f64> {
    let number = value
        .as_f64()
        .filter(|n| n.is_finite())
        .ok_or_else(|| LedgerError::input_invalid(format!("{path} must be a finite number")))?;
    Ok(number)
}

fn number_field(object: &Map<String, Value>, key: &str, path: &str) -> LedgerResult<f64> {
    number_in(need(object, key, path)?, &path_of(path, key))
}

fn int_in(value: &Value, path: &str, min: Option<i64>) -> LedgerResult<i64> {
    let number = value
        .as_number()
        .ok_or_else(|| LedgerError::input_invalid(format!("{path} must be an integer")))?;
    let parsed = if let Some(value) = number.as_i64() {
        value
    } else if let Some(value) = number.as_f64() {
        if !value.is_finite() || value.fract() != 0.0 {
            return Err(LedgerError::input_invalid(format!(
                "{path} must be an integer"
            )));
        }
        if value < i64::MIN as f64 || value > i64::MAX as f64 {
            return Err(LedgerError::input_invalid(format!(
                "{path} is outside the supported integer range"
            )));
        }
        value as i64
    } else {
        return Err(LedgerError::input_invalid(format!(
            "{path} must be an integer"
        )));
    };
    if let Some(min) = min
        && parsed < min
    {
        return Err(LedgerError::input_invalid(format!(
            "{path} must be >= {min}"
        )));
    }
    Ok(parsed)
}

fn int_field(
    object: &Map<String, Value>,
    key: &str,
    path: &str,
    min: Option<i64>,
) -> LedgerResult<i64> {
    int_in(need(object, key, path)?, &path_of(path, key), min)
}

fn opt_int_field(
    object: &Map<String, Value>,
    key: &str,
    path: &str,
    min: Option<i64>,
) -> LedgerResult<Option<i64>> {
    match optional(object, key) {
        None => Ok(None),
        Some(value) => Ok(Some(int_in(
            value,
            &path_of(path, key),
            min,
        )?)),
    }
}

fn bool_in(value: &Value, path: &str) -> LedgerResult<bool> {
    value
        .as_bool()
        .ok_or_else(|| LedgerError::input_invalid(format!("{path} must be a boolean")))
}

fn bool_field(object: &Map<String, Value>, key: &str, path: &str) -> LedgerResult<bool> {
    bool_in(need(object, key, path)?, &path_of(path, key))
}

fn array_in<'a>(value: &'a Value, path: &str) -> LedgerResult<&'a Vec<Value>> {
    value
        .as_array()
        .ok_or_else(|| LedgerError::input_invalid(format!("{path} must be an array")))
}

fn array_field<'a>(
    object: &'a Map<String, Value>,
    key: &str,
    path: &str,
) -> LedgerResult<&'a Vec<Value>> {
    array_in(need(object, key, path)?, &path_of(path, key))
}

fn opt_array_field<'a>(
    object: &'a Map<String, Value>,
    key: &str,
    path: &str,
) -> LedgerResult<Option<&'a Vec<Value>>> {
    match optional(object, key) {
        None => Ok(None),
        Some(value) => Ok(Some(array_in(value, &path_of(path, key))?)),
    }
}

fn string_array(
    values: &[Value],
    path: &str,
    min_items: usize,
    max_items: Option<usize>,
    min_len: usize,
    max_len: Option<usize>,
) -> LedgerResult<Vec<String>> {
    if values.len() < min_items {
        return Err(LedgerError::input_invalid(format!(
            "{path} must have at least {min_items} items"
        )));
    }
    if let Some(max_items) = max_items
        && values.len() > max_items
    {
        return Err(LedgerError::input_invalid(format!(
            "{path} must have at most {max_items} items"
        )));
    }
    let mut out = Vec::with_capacity(values.len());
    for (index, value) in values.iter().enumerate() {
        out.push(string_in(
            value,
            &format!("{path}[{index}]"),
            min_len,
            max_len,
        )?);
    }
    Ok(out)
}

fn parse_enum<T>(value: &str, path: &str, parse: fn(&str) -> Option<T>) -> LedgerResult<T> {
    parse(value)
        .ok_or_else(|| LedgerError::input_invalid(format!("{path} has an unsupported value")))
}

fn enum_field<T>(
    object: &Map<String, Value>,
    key: &str,
    path: &str,
    parse: fn(&str) -> Option<T>,
) -> LedgerResult<T> {
    let value = need(object, key, path)?;
    let text = value
        .as_str()
        .ok_or_else(|| LedgerError::input_invalid(format!("{path}.{key} must be a string")))?;
    parse_enum(text, &path_of(path, key), parse)
}

fn number_value(number: f64) -> Value {
    if !number.is_finite() {
        return Value::Null;
    }
    if number.fract() == 0.0
        && number >= i64::MIN as f64
        && number <= i64::MAX as f64
        && number.abs() < 9.0e15
    {
        Value::from(number as i64)
    } else {
        Value::from(number)
    }
}

fn put_str(map: &mut Map<String, Value>, key: &str, value: &str) {
    map.insert(key.to_owned(), Value::String(value.to_owned()));
}

fn put_opt_str(map: &mut Map<String, Value>, key: &str, value: Option<&str>) {
    if let Some(value) = value {
        put_str(map, key, value);
    }
}

fn put_opt_json<T>(map: &mut Map<String, Value>, key: &str, value: Option<&T>, to_json: fn(&T) -> Value) {
    if let Some(value) = value {
        map.insert(key.to_owned(), to_json(value));
    }
}

/// Bound scope tuple.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    pub tenant_id: String,
    pub workspace_id: String,
    pub owner_id: String,
}

impl Scope {
    /// Parse and validate one scope object with camelCase field names.
    pub fn from_json(value: &Value) -> LedgerResult<Self> {
        let object = object(value, "scope")?;
        Ok(Self {
            tenant_id: string_field(object, "tenantId", "scope", 1, None)?,
            workspace_id: string_field(object, "workspaceId", "scope", 1, None)?,
            owner_id: string_field(object, "ownerId", "scope", 1, None)?,
        })
    }

    /// Serialize with the contract's camelCase field names.
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "tenantId", &self.tenant_id);
        put_str(&mut map, "workspaceId", &self.workspace_id);
        put_str(&mut map, "ownerId", &self.owner_id);
        Value::Object(map)
    }

    /// Enforce scope field bounds.
    pub fn validate(&self) -> LedgerResult<()> {
        Self::from_json(&self.to_json()).map(|_| ())
    }
}

macro_rules! string_enum {
    (
        $(#[$meta:meta])*
        pub enum $name:ident { $( $variant:ident => $text:literal ),+ $(,)? }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name {
            $( $variant ),+
        }

        impl $name {
            /// Parse the contract wire string.
            pub fn parse(value: &str) -> Option<Self> {
                match value {
                    $( $text => Some(Self::$variant), )+
                    _ => None,
                }
            }

            /// Stable contract wire string.
            pub const fn as_str(self) -> &'static str {
                match self {
                    $( Self::$variant => $text, )+
                }
            }
        }
    };
}

string_enum! {
    /// Lifecycle status of a memory root.
    pub enum MemoryStatus {
        Candidate => "candidate",
        Review => "review",
        Active => "active",
        Superseded => "superseded",
        Retracted => "retracted",
        Deleted => "deleted",
    }
}

string_enum! {
    /// Authority tier.
    pub enum AuthorityTier {
        Authoritative => "authoritative",
        Inferred => "inferred",
        Derived => "derived",
    }
}

string_enum! {
    /// Kind of a memory body.
    pub enum RecordKind {
        Observation => "observation",
        Measure => "measure",
        Score => "score",
        Claim => "claim",
        Stance => "stance",
        EpisodeRef => "episodeRef",
        ProcedureRef => "procedureRef",
        Derived => "derived",
    }
}

string_enum! {
    /// Declared use of a stored record.
    pub enum UsePurpose {
        Fact => "fact",
        System => "system",
        VectorText => "vector_text",
        Recall => "recall",
    }
}

string_enum! {
    /// Retention class.
    pub enum RetentionClass {
        Session => "session",
        Short => "short",
        Long => "long",
        Permanent => "permanent",
    }
}

string_enum! {
    /// Relation kind.
    pub enum RelationType {
        Supplement => "supplement",
        Supersede => "supersede",
        Contradict => "contradict",
        Derive => "derive",
    }
}

string_enum! {
    /// Entity role of a knower.
    pub enum KnowerType {
        Person => "person",
        Agent => "agent",
        Sensor => "sensor",
        Model => "model",
    }
}

string_enum! {
    /// Outbox status machine state.
    pub enum IngestStatus {
        Pending => "pending",
        Leased => "leased",
        Extracted => "extracted",
        Candidate => "candidate",
        Committed => "committed",
        Review => "review",
        RetryWait => "retry_wait",
        DeadLettered => "dead_lettered",
    }
}

string_enum! {
    /// Erasure target type.
    pub enum ErasureTargetType {
        Memory => "memory",
        SourceFingerprint => "sourceFingerprint",
        Scope => "scope",
    }
}

string_enum! {
    /// Alias surface-form kind.
    pub enum AliasKind {
        Pref => "pref",
        Alt => "alt",
        Hidden => "hidden",
        Translit => "translit",
    }
}

string_enum! {
    /// Alias lifecycle status.
    pub enum AliasStatus {
        Candidate => "candidate",
        Active => "active",
        Retired => "retired",
    }
}

string_enum! {
    /// Facet value data type.
    pub enum ValueType {
        Text => "text",
        Number => "number",
        Boolean => "boolean",
        Enum => "enum",
        Ref => "ref",
    }
}

string_enum! {
    /// Facet sensitivity.
    pub enum Sensitivity {
        Public => "public",
        Internal => "internal",
        Sensitive => "sensitive",
    }
}

string_enum! {
    /// Facet visibility layer (not an access-control level).
    pub enum VisibilityLayer {
        Default => "default",
        Probe => "probe",
        Unknown => "unknown",
    }
}

/// One bounded facet value (discriminated by `type`).
#[derive(Debug, Clone, PartialEq)]
pub enum FacetValue {
    Text { text: String },
    Number { number: f64, unit: String },
    Boolean { boolean: bool },
    Enum { value: String },
    Ref { reference: String },
}

impl FacetValue {
    /// Parse and validate one `facetValue`.
    pub fn from_json(value: &Value) -> LedgerResult<Self> {
        let object = object(value, "value")?;
        let tag = enum_field(object, "type", "value", ValueType::parse)?;
        match tag {
            ValueType::Text => Ok(Self::Text {
                text: string_field(object, "text", "value", 0, Some(4096))?,
            }),
            ValueType::Number => {
                let number = number_field(object, "number", "value")?;
                let unit = string_field(object, "unit", "value", 1, Some(64))?;
                Ok(Self::Number { number, unit })
            }
            ValueType::Boolean => Ok(Self::Boolean {
                boolean: bool_field(object, "boolean", "value")?,
            }),
            ValueType::Enum => Ok(Self::Enum {
                value: string_field(object, "value", "value", 1, Some(128))?,
            }),
            ValueType::Ref => Ok(Self::Ref {
                reference: string_field(object, "ref", "value", 1, Some(512))?,
            }),
        }
    }

    /// Serialize with the contract's discriminated union shape.
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        match self {
            Self::Text { text } => {
                put_str(&mut map, "type", "text");
                put_str(&mut map, "text", text);
            }
            Self::Number { number, unit } => {
                put_str(&mut map, "type", "number");
                map.insert("number".to_owned(), number_value(*number));
                put_str(&mut map, "unit", unit);
            }
            Self::Boolean { boolean } => {
                put_str(&mut map, "type", "boolean");
                map.insert("boolean".to_owned(), Value::Bool(*boolean));
            }
            Self::Enum { value } => {
                put_str(&mut map, "type", "enum");
                put_str(&mut map, "value", value);
            }
            Self::Ref { reference } => {
                put_str(&mut map, "type", "ref");
                put_str(&mut map, "ref", reference);
            }
        }
        Value::Object(map)
    }

    /// Enforce value bounds.
    pub fn validate(&self) -> LedgerResult<()> {
        Self::from_json(&self.to_json()).map(|_| ())
    }
}

/// Who holds a view, under which scale and reference frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Knower {
    pub knower_id: String,
    pub knower_type: KnowerType,
    pub scale_version: Option<String>,
    pub reference_frame: Option<String>,
}

impl Knower {
    /// Parse and validate one `knower`.
    pub fn from_json(value: &Value, path: &str) -> LedgerResult<Self> {
        let object = object(value, path)?;
        Ok(Self {
            knower_id: string_field(object, "knowerId", path, 1, Some(128))?,
            knower_type: enum_field(object, "knowerType", path, KnowerType::parse)?,
            scale_version: opt_string_field(object, "scaleVersion", path, 1, Some(64))?,
            reference_frame: opt_string_field(object, "referenceFrame", path, 1, Some(128))?,
        })
    }

    /// Serialize with the contract's camelCase field names.
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "knowerId", &self.knower_id);
        put_str(&mut map, "knowerType", self.knower_type.as_str());
        put_opt_str(&mut map, "scaleVersion", self.scale_version.as_deref());
        put_opt_str(&mut map, "referenceFrame", self.reference_frame.as_deref());
        Value::Object(map)
    }

    /// Enforce knower bounds.
    pub fn validate(&self) -> LedgerResult<()> {
        Self::from_json(&self.to_json(), "knower").map(|_| ())
    }
}

/// Calibrated confidence.
#[derive(Debug, Clone, PartialEq)]
pub struct Confidence {
    pub value: f64,
    pub method: String,
}

impl Confidence {
    /// Parse and validate one `confidence`.
    pub fn from_json(value: &Value, path: &str) -> LedgerResult<Self> {
        let object = object(value, path)?;
        let score = number_field(object, "value", path)?;
        if !(0.0..=1.0).contains(&score) {
            return Err(LedgerError::input_invalid(format!(
                "{path}.value must be within 0..=1"
            )));
        }
        Ok(Self {
            value: score,
            method: string_field(object, "method", path, 1, Some(128))?,
        })
    }

    /// Serialize with the contract's camelCase field names.
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("value".to_owned(), number_value(self.value));
        put_str(&mut map, "method", &self.method);
        Value::Object(map)
    }

    /// Enforce confidence bounds.
    pub fn validate(&self) -> LedgerResult<()> {
        Self::from_json(&self.to_json(), "confidence").map(|_| ())
    }
}

/// Derivation chain of a derived/measure record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Derivation {
    pub derived_from: Vec<String>,
    pub derivator: String,
    pub derivator_version: String,
}

impl Derivation {
    /// Parse and validate one `derivation`.
    pub fn from_json(value: &Value, path: &str) -> LedgerResult<Self> {
        let object = object(value, path)?;
        let derived_from = string_array(
            array_field(object, "derivedFrom", path)?,
            &path_of(path, "derivedFrom"),
            1,
            None,
            1,
            Some(256),
        )?;
        Ok(Self {
            derived_from,
            derivator: string_field(object, "derivator", path, 1, Some(128))?,
            derivator_version: string_field(object, "derivatorVersion", path, 1, Some(64))?,
        })
    }

    /// Serialize with the contract's camelCase field names.
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert(
            "derivedFrom".to_owned(),
            Value::Array(
                self.derived_from
                    .iter()
                    .map(|value| Value::String(value.clone()))
                    .collect(),
            ),
        );
        put_str(&mut map, "derivator", &self.derivator);
        put_str(&mut map, "derivatorVersion", &self.derivator_version);
        Value::Object(map)
    }

    /// Enforce derivation bounds.
    pub fn validate(&self) -> LedgerResult<()> {
        Self::from_json(&self.to_json(), "derivation").map(|_| ())
    }
}

/// One source's contribution to a measure.
#[derive(Debug, Clone, PartialEq)]
pub struct MeasureSource {
    pub knower_id: String,
    pub knower_type: KnowerType,
    pub value: FacetValue,
    pub confidence: Option<Confidence>,
    pub observed_at: i64,
    pub source_seqs: Option<Vec<i64>>,
}

impl MeasureSource {
    /// Parse and validate one `measureSource`.
    pub fn from_json(value: &Value, path: &str) -> LedgerResult<Self> {
        let object = object(value, path)?;
        let source_seqs = match opt_array_field(object, "sourceSeqs", path)? {
            None => None,
            Some(values) => {
                if values.is_empty() || values.len() > 64 {
                    return Err(LedgerError::input_invalid(format!(
                        "{path}.sourceSeqs must contain 1..=64 items"
                    )));
                }
                let mut seqs = Vec::with_capacity(values.len());
                for (index, item) in values.iter().enumerate() {
                    seqs.push(int_in(
                        item,
                        &format!("{path}.sourceSeqs[{index}]"),
                        Some(0),
                    )?);
                }
                Some(seqs)
            }
        };
        Ok(Self {
            knower_id: string_field(object, "knowerId", path, 1, Some(128))?,
            knower_type: enum_field(object, "knowerType", path, KnowerType::parse)?,
            value: FacetValue::from_json(need(object, "value", path)?)?,
            confidence: match optional(object, "confidence") {
                None => None,
                Some(value) => Some(Confidence::from_json(
                    value,
                    &path_of(path, "confidence"),
                )?),
            },
            observed_at: int_field(object, "observedAt", path, Some(0))?,
            source_seqs,
        })
    }

    /// Serialize with the contract's camelCase field names.
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "knowerId", &self.knower_id);
        put_str(&mut map, "knowerType", self.knower_type.as_str());
        map.insert("value".to_owned(), self.value.to_json());
        put_opt_json(&mut map, "confidence", self.confidence.as_ref(), |v| {
            v.to_json()
        });
        map.insert("observedAt".to_owned(), Value::from(self.observed_at));
        if let Some(seqs) = &self.source_seqs {
            map.insert(
                "sourceSeqs".to_owned(),
                Value::Array(seqs.iter().map(|v| Value::from(*v)).collect()),
            );
        }
        Value::Object(map)
    }

    /// Enforce measure-source bounds.
    pub fn validate(&self) -> LedgerResult<()> {
        Self::from_json(&self.to_json(), "source").map(|_| ())
    }
}

/// Disagreement state between sources.
#[derive(Debug, Clone, PartialEq)]
pub struct Disagreement {
    pub present: bool,
    pub spread: Option<f64>,
}

impl Disagreement {
    /// Parse and validate one `disagreement`.
    pub fn from_json(value: &Value, path: &str) -> LedgerResult<Self> {
        let object = object(value, path)?;
        let spread = match optional(object, "spread") {
            None => None,
            Some(value) => {
                let spread = number_in(value, &path_of(path, "spread"))?;
                if spread < 0.0 {
                    return Err(LedgerError::input_invalid(format!(
                        "{path}.spread must be >= 0"
                    )));
                }
                Some(spread)
            }
        };
        Ok(Self {
            present: bool_field(object, "present", path)?,
            spread,
        })
    }

    /// Serialize with the contract's camelCase field names.
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("present".to_owned(), Value::Bool(self.present));
        if let Some(spread) = self.spread {
            map.insert("spread".to_owned(), number_value(spread));
        }
        Value::Object(map)
    }

    /// Enforce disagreement bounds.
    pub fn validate(&self) -> LedgerResult<()> {
        Self::from_json(&self.to_json(), "disagreement").map(|_| ())
    }
}

/// Optional write-time evidence excerpt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceSnapshot {
    pub text: String,
    pub captured_at: i64,
}

impl EvidenceSnapshot {
    /// Parse and validate one `evidenceSnapshot`.
    pub fn from_json(value: &Value, path: &str) -> LedgerResult<Self> {
        let object = object(value, path)?;
        Ok(Self {
            text: string_field(object, "text", path, 1, Some(4096))?,
            captured_at: int_field(object, "capturedAt", path, Some(0))?,
        })
    }

    /// Serialize with the contract's camelCase field names.
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "text", &self.text);
        map.insert("capturedAt".to_owned(), Value::from(self.captured_at));
        Value::Object(map)
    }

    /// Enforce evidence bounds.
    pub fn validate(&self) -> LedgerResult<()> {
        Self::from_json(&self.to_json(), "evidenceSnapshot").map(|_| ())
    }
}

/// One memory root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootRecord {
    pub memory_id: String,
    pub tenant_id: String,
    pub workspace_id: String,
    pub owner_id: String,
    pub generation: i64,
    pub head_revision_id: String,
    pub status: MemoryStatus,
    pub schema_version: i64,
    pub erasure_receipt: Option<String>,
}

impl RootRecord {
    /// Parse and validate one root record.
    pub fn from_json(value: &Value) -> LedgerResult<Self> {
        let object = object(value, "root")?;
        Ok(Self {
            memory_id: string_field(object, "memoryId", "root", 1, None)?,
            tenant_id: string_field(object, "tenantId", "root", 1, None)?,
            workspace_id: string_field(object, "workspaceId", "root", 1, None)?,
            owner_id: string_field(object, "ownerId", "root", 1, None)?,
            generation: int_field(object, "generation", "root", Some(1))?,
            head_revision_id: string_field(object, "headRevisionId", "root", 1, None)?,
            status: enum_field(object, "status", "root", MemoryStatus::parse)?,
            schema_version: int_field(object, "schemaVersion", "root", Some(1))?,
            erasure_receipt: opt_string_field(object, "erasureReceipt", "root", 0, None)?,
        })
    }

    /// Serialize with the contract's camelCase field names.
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "memoryId", &self.memory_id);
        put_str(&mut map, "tenantId", &self.tenant_id);
        put_str(&mut map, "workspaceId", &self.workspace_id);
        put_str(&mut map, "ownerId", &self.owner_id);
        map.insert("generation".to_owned(), Value::from(self.generation));
        put_str(&mut map, "headRevisionId", &self.head_revision_id);
        put_str(&mut map, "status", self.status.as_str());
        map.insert("schemaVersion".to_owned(), Value::from(self.schema_version));
        put_opt_str(&mut map, "erasureReceipt", self.erasure_receipt.as_deref());
        Value::Object(map)
    }

    /// Enforce root field bounds.
    pub fn validate(&self) -> LedgerResult<()> {
        Self::from_json(&self.to_json()).map(|_| ())
    }
}

/// One immutable revision.
#[derive(Debug, Clone, PartialEq)]
pub struct RevisionRecord {
    pub revision_id: String,
    pub memory_id: String,
    pub generation: i64,
    pub schema_version: i64,
    pub kind: RecordKind,
    pub authority: AuthorityTier,
    pub value: FacetValue,
    pub subject_id: String,
    pub facet_id: String,
    pub object_type: Option<String>,
    pub space: Option<String>,
    pub knower: Option<Knower>,
    pub observer: Option<Knower>,
    pub source_refs: Vec<String>,
    pub producer: Option<String>,
    pub producer_version: Option<String>,
    pub derivation: Option<Derivation>,
    pub comparability_key: Option<String>,
    pub fusion_policy_version: Option<String>,
    pub scale_version: Option<String>,
    pub computed_at: Option<i64>,
    pub observed_at: i64,
    pub valid_from: Option<i64>,
    pub valid_to: Option<i64>,
    pub recorded_at: i64,
    pub relation_type: Option<RelationType>,
    pub relation_refs: Option<Vec<String>>,
    pub supersedes_revision_id: Option<String>,
    pub confidence: Option<Confidence>,
    pub allowed_uses: Option<Vec<UsePurpose>>,
    pub forbidden_uses: Option<Vec<UsePurpose>>,
    pub retention_class: Option<RetentionClass>,
    pub expires_at: Option<i64>,
    pub erasure_rule_id: Option<String>,
    pub change_reason: String,
    pub tags: Option<Vec<String>>,
    pub content_hash: String,
    pub evidence_snapshot: Option<EvidenceSnapshot>,
    pub sources: Option<Vec<MeasureSource>>,
    pub disagreement: Option<Disagreement>,
    pub minority_views: Option<Vec<MeasureSource>>,
}

fn use_purpose_array(value: &Value, path: &str) -> LedgerResult<Vec<UsePurpose>> {
    let values = array_in(value, path)?;
    let mut out = Vec::with_capacity(values.len());
    for (index, item) in values.iter().enumerate() {
        let text = item
            .as_str()
            .ok_or_else(|| LedgerError::input_invalid(format!("{path}[{index}] must be a string")))?;
        out.push(parse_enum(
            text,
            &format!("{path}[{index}]"),
            UsePurpose::parse,
        )?);
    }
    Ok(out)
}

fn measure_source_array(value: &Value, path: &str) -> LedgerResult<Vec<MeasureSource>> {
    let values = array_in(value, path)?;
    let mut out = Vec::with_capacity(values.len());
    for (index, item) in values.iter().enumerate() {
        out.push(MeasureSource::from_json(
            item,
            &format!("{path}[{index}]"),
        )?);
    }
    Ok(out)
}

impl RevisionRecord {
    /// Parse and validate one revision record.
    pub fn from_json(value: &Value) -> LedgerResult<Self> {
        let object = object(value, "revision")?;
        let relation_refs = match opt_array_field(object, "relationRefs", "revision")? {
            None => None,
            Some(values) => Some(string_array(
                values,
                "revision.relationRefs",
                0,
                None,
                1,
                Some(256),
            )?),
        };
        let tags = match opt_array_field(object, "tags", "revision")? {
            None => None,
            Some(values) => Some(string_array(
                values,
                "revision.tags",
                0,
                Some(8),
                1,
                Some(32),
            )?),
        };
        let allowed_uses = match optional(object, "allowedUses") {
            None => None,
            Some(value) => Some(use_purpose_array(value, "revision.allowedUses")?),
        };
        let forbidden_uses = match optional(object, "forbiddenUses") {
            None => None,
            Some(value) => Some(use_purpose_array(value, "revision.forbiddenUses")?),
        };
        let sources = match optional(object, "sources") {
            None => None,
            Some(value) => Some(measure_source_array(value, "revision.sources")?),
        };
        let minority_views = match optional(object, "minorityViews") {
            None => None,
            Some(value) => Some(measure_source_array(value, "revision.minorityViews")?),
        };
        Ok(Self {
            revision_id: string_field(object, "revisionId", "revision", 1, None)?,
            memory_id: string_field(object, "memoryId", "revision", 1, None)?,
            generation: int_field(object, "generation", "revision", Some(1))?,
            schema_version: int_field(object, "schemaVersion", "revision", Some(1))?,
            kind: enum_field(object, "kind", "revision", RecordKind::parse)?,
            authority: enum_field(object, "authority", "revision", AuthorityTier::parse)?,
            value: FacetValue::from_json(need(object, "value", "revision")?)?,
            subject_id: string_field(object, "subjectId", "revision", 1, Some(128))?,
            facet_id: string_field(object, "facetId", "revision", 1, Some(128))?,
            object_type: opt_string_field(object, "objectType", "revision", 1, Some(128))?,
            space: opt_string_field(object, "space", "revision", 1, Some(128))?,
            knower: match optional(object, "knower") {
                None => None,
                Some(value) => Some(Knower::from_json(value, "revision.knower")?),
            },
            observer: match optional(object, "observer") {
                None => None,
                Some(value) => Some(Knower::from_json(value, "revision.observer")?),
            },
            source_refs: string_array(
                array_field(object, "sourceRefs", "revision")?,
                "revision.sourceRefs",
                1,
                None,
                1,
                None,
            )?,
            producer: opt_string_field(object, "producer", "revision", 1, Some(128))?,
            producer_version: opt_string_field(
                object,
                "producerVersion",
                "revision",
                1,
                Some(64),
            )?,
            derivation: match optional(object, "derivation") {
                None => None,
                Some(value) => Some(Derivation::from_json(value, "revision.derivation")?),
            },
            comparability_key: opt_string_field(
                object,
                "comparabilityKey",
                "revision",
                1,
                Some(128),
            )?,
            fusion_policy_version: opt_string_field(
                object,
                "fusionPolicyVersion",
                "revision",
                1,
                Some(64),
            )?,
            scale_version: opt_string_field(object, "scaleVersion", "revision", 1, Some(64))?,
            computed_at: opt_int_field(object, "computedAt", "revision", Some(0))?,
            observed_at: int_field(object, "observedAt", "revision", Some(0))?,
            valid_from: opt_int_field(object, "validFrom", "revision", Some(0))?,
            valid_to: opt_int_field(object, "validTo", "revision", Some(0))?,
            recorded_at: int_field(object, "recordedAt", "revision", Some(0))?,
            relation_type: match optional(object, "relationType") {
                None => None,
                Some(value) => {
                    let text = value.as_str().ok_or_else(|| {
                        LedgerError::input_invalid("revision.relationType must be a string")
                    })?;
                    Some(parse_enum(text, "revision.relationType", RelationType::parse)?)
                }
            },
            relation_refs,
            supersedes_revision_id: opt_string_field(
                object,
                "supersedesRevisionId",
                "revision",
                0,
                None,
            )?,
            confidence: match optional(object, "confidence") {
                None => None,
                Some(value) => Some(Confidence::from_json(value, "revision.confidence")?),
            },
            allowed_uses,
            forbidden_uses,
            retention_class: match optional(object, "retentionClass") {
                None => None,
                Some(value) => {
                    let text = value.as_str().ok_or_else(|| {
                        LedgerError::input_invalid("revision.retentionClass must be a string")
                    })?;
                    Some(parse_enum(
                        text,
                        "revision.retentionClass",
                        RetentionClass::parse,
                    )?)
                }
            },
            expires_at: opt_int_field(object, "expiresAt", "revision", Some(0))?,
            erasure_rule_id: opt_string_field(object, "erasureRuleId", "revision", 1, Some(128))?,
            change_reason: string_field(object, "changeReason", "revision", 1, Some(256))?,
            tags,
            content_hash: string_field(object, "contentHash", "revision", 1, None)?,
            evidence_snapshot: match optional(object, "evidenceSnapshot") {
                None => None,
                Some(value) => Some(EvidenceSnapshot::from_json(
                    value,
                    "revision.evidenceSnapshot",
                )?),
            },
            sources,
            disagreement: match optional(object, "disagreement") {
                None => None,
                Some(value) => Some(Disagreement::from_json(value, "revision.disagreement")?),
            },
            minority_views,
        })
    }

    /// Serialize with the contract's camelCase field names.
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "revisionId", &self.revision_id);
        put_str(&mut map, "memoryId", &self.memory_id);
        map.insert("generation".to_owned(), Value::from(self.generation));
        map.insert("schemaVersion".to_owned(), Value::from(self.schema_version));
        put_str(&mut map, "kind", self.kind.as_str());
        put_str(&mut map, "authority", self.authority.as_str());
        map.insert("value".to_owned(), self.value.to_json());
        put_str(&mut map, "subjectId", &self.subject_id);
        put_str(&mut map, "facetId", &self.facet_id);
        put_opt_str(&mut map, "objectType", self.object_type.as_deref());
        put_opt_str(&mut map, "space", self.space.as_deref());
        put_opt_json(&mut map, "knower", self.knower.as_ref(), |v| v.to_json());
        put_opt_json(&mut map, "observer", self.observer.as_ref(), |v| {
            v.to_json()
        });
        map.insert(
            "sourceRefs".to_owned(),
            Value::Array(
                self.source_refs
                    .iter()
                    .map(|v| Value::String(v.clone()))
                    .collect(),
            ),
        );
        put_opt_str(&mut map, "producer", self.producer.as_deref());
        put_opt_str(
            &mut map,
            "producerVersion",
            self.producer_version.as_deref(),
        );
        put_opt_json(&mut map, "derivation", self.derivation.as_ref(), |v| {
            v.to_json()
        });
        put_opt_str(
            &mut map,
            "comparabilityKey",
            self.comparability_key.as_deref(),
        );
        put_opt_str(
            &mut map,
            "fusionPolicyVersion",
            self.fusion_policy_version.as_deref(),
        );
        put_opt_str(&mut map, "scaleVersion", self.scale_version.as_deref());
        if let Some(value) = self.computed_at {
            map.insert("computedAt".to_owned(), Value::from(value));
        }
        map.insert("observedAt".to_owned(), Value::from(self.observed_at));
        if let Some(value) = self.valid_from {
            map.insert("validFrom".to_owned(), Value::from(value));
        }
        if let Some(value) = self.valid_to {
            map.insert("validTo".to_owned(), Value::from(value));
        }
        map.insert("recordedAt".to_owned(), Value::from(self.recorded_at));
        if let Some(value) = self.relation_type {
            put_str(&mut map, "relationType", value.as_str());
        }
        if let Some(values) = &self.relation_refs {
            map.insert(
                "relationRefs".to_owned(),
                Value::Array(values.iter().map(|v| Value::String(v.clone())).collect()),
            );
        }
        put_opt_str(
            &mut map,
            "supersedesRevisionId",
            self.supersedes_revision_id.as_deref(),
        );
        put_opt_json(&mut map, "confidence", self.confidence.as_ref(), |v| {
            v.to_json()
        });
        if let Some(values) = &self.allowed_uses {
            map.insert(
                "allowedUses".to_owned(),
                Value::Array(
                    values
                        .iter()
                        .map(|v| Value::String(v.as_str().to_owned()))
                        .collect(),
                ),
            );
        }
        if let Some(values) = &self.forbidden_uses {
            map.insert(
                "forbiddenUses".to_owned(),
                Value::Array(
                    values
                        .iter()
                        .map(|v| Value::String(v.as_str().to_owned()))
                        .collect(),
                ),
            );
        }
        if let Some(value) = self.retention_class {
            put_str(&mut map, "retentionClass", value.as_str());
        }
        if let Some(value) = self.expires_at {
            map.insert("expiresAt".to_owned(), Value::from(value));
        }
        put_opt_str(&mut map, "erasureRuleId", self.erasure_rule_id.as_deref());
        put_str(&mut map, "changeReason", &self.change_reason);
        if let Some(values) = &self.tags {
            map.insert(
                "tags".to_owned(),
                Value::Array(values.iter().map(|v| Value::String(v.clone())).collect()),
            );
        }
        put_str(&mut map, "contentHash", &self.content_hash);
        put_opt_json(
            &mut map,
            "evidenceSnapshot",
            self.evidence_snapshot.as_ref(),
            |v| v.to_json(),
        );
        if let Some(values) = &self.sources {
            map.insert(
                "sources".to_owned(),
                Value::Array(values.iter().map(|v| v.to_json()).collect()),
            );
        }
        put_opt_json(&mut map, "disagreement", self.disagreement.as_ref(), |v| {
            v.to_json()
        });
        if let Some(values) = &self.minority_views {
            map.insert(
                "minorityViews".to_owned(),
                Value::Array(values.iter().map(|v| v.to_json()).collect()),
            );
        }
        Value::Object(map)
    }

    /// Enforce revision field bounds.
    pub fn validate(&self) -> LedgerResult<()> {
        Self::from_json(&self.to_json()).map(|_| ())
    }
}

/// Candidate payload in the ingest outbox.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IngestCandidate {
    pub subject_id: String,
    pub facet_id: String,
    pub object_type: Option<String>,
    pub space: Option<String>,
    pub body: String,
    pub subject_label: Option<String>,
    pub facet_label: Option<String>,
    pub lang: Option<String>,
    pub aliases: Option<Vec<String>>,
}

impl IngestCandidate {
    /// Parse and validate one ingest candidate.
    pub fn from_json(value: &Value, path: &str) -> LedgerResult<Self> {
        let object = object(value, path)?;
        let aliases = match opt_array_field(object, "aliases", path)? {
            None => None,
            Some(values) => Some(string_array(
                values,
                &path_of(path, "aliases"),
                0,
                Some(4),
                1,
                Some(64),
            )?),
        };
        Ok(Self {
            subject_id: string_field(object, "subjectId", path, 1, Some(128))?,
            facet_id: string_field(object, "facetId", path, 1, Some(128))?,
            object_type: opt_string_field(object, "objectType", path, 1, Some(128))?,
            space: opt_string_field(object, "space", path, 1, Some(128))?,
            body: string_field(object, "body", path, 1, Some(4096))?,
            subject_label: opt_string_field(object, "subjectLabel", path, 1, Some(64))?,
            facet_label: opt_string_field(object, "facetLabel", path, 1, Some(64))?,
            lang: opt_string_field(object, "lang", path, 1, Some(35))?,
            aliases,
        })
    }

    /// Serialize with the contract's camelCase field names.
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "subjectId", &self.subject_id);
        put_str(&mut map, "facetId", &self.facet_id);
        put_opt_str(&mut map, "objectType", self.object_type.as_deref());
        put_opt_str(&mut map, "space", self.space.as_deref());
        put_str(&mut map, "body", &self.body);
        put_opt_str(&mut map, "subjectLabel", self.subject_label.as_deref());
        put_opt_str(&mut map, "facetLabel", self.facet_label.as_deref());
        put_opt_str(&mut map, "lang", self.lang.as_deref());
        if let Some(values) = &self.aliases {
            map.insert(
                "aliases".to_owned(),
                Value::Array(values.iter().map(|v| Value::String(v.clone())).collect()),
            );
        }
        Value::Object(map)
    }

    /// Enforce candidate bounds (notably `aliases` items <= 64 characters).
    pub fn validate(&self) -> LedgerResult<()> {
        Self::from_json(&self.to_json(), "candidate").map(|_| ())
    }
}

/// Duplicate-suppression trace on an ingest record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dedupe {
    pub canonical_memory_id: String,
    pub at: i64,
}

impl Dedupe {
    /// Parse and validate one `dedupe`.
    pub fn from_json(value: &Value, path: &str) -> LedgerResult<Self> {
        let object = object(value, path)?;
        Ok(Self {
            canonical_memory_id: string_field(object, "canonicalMemoryId", path, 1, None)?,
            at: int_field(object, "at", path, Some(0))?,
        })
    }

    /// Serialize with the contract's camelCase field names.
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "canonicalMemoryId", &self.canonical_memory_id);
        map.insert("at".to_owned(), Value::from(self.at));
        Value::Object(map)
    }

    /// Enforce dedupe bounds.
    pub fn validate(&self) -> LedgerResult<()> {
        Self::from_json(&self.to_json(), "dedupe").map(|_| ())
    }
}

/// One ingest operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IngestRecord {
    pub operation_id: String,
    pub tenant_id: String,
    pub source_ref: String,
    pub extractor_version: String,
    pub change_reason: String,
    pub candidate: Option<IngestCandidate>,
    pub candidates: Option<Vec<IngestCandidate>>,
    pub dedupe: Option<Dedupe>,
    pub status: IngestStatus,
    pub lease_until: Option<i64>,
    pub attempt: i64,
    pub next_attempt_at: Option<i64>,
    pub result_revision_id: Option<String>,
    pub error: Option<String>,
}

impl IngestRecord {
    /// Parse and validate one ingest record.
    pub fn from_json(value: &Value) -> LedgerResult<Self> {
        let object = object(value, "ingest")?;
        let candidate = match optional(object, "candidate") {
            None => None,
            Some(value) => Some(IngestCandidate::from_json(value, "ingest.candidate")?),
        };
        let candidates = match opt_array_field(object, "candidates", "ingest")? {
            None => None,
            Some(values) => {
                if values.len() > 8 {
                    return Err(LedgerError::input_invalid(
                        "ingest.candidates must have at most 8 items",
                    ));
                }
                let mut out = Vec::with_capacity(values.len());
                for (index, value) in values.iter().enumerate() {
                    out.push(IngestCandidate::from_json(
                        value,
                        &format!("ingest.candidates[{index}]"),
                    )?);
                }
                Some(out)
            }
        };
        let dedupe = match optional(object, "dedupe") {
            None => None,
            Some(value) => Some(Dedupe::from_json(value, "ingest.dedupe")?),
        };
        Ok(Self {
            operation_id: string_field(object, "operationId", "ingest", 1, None)?,
            tenant_id: string_field(object, "tenantId", "ingest", 1, None)?,
            source_ref: string_field(object, "sourceRef", "ingest", 1, None)?,
            extractor_version: string_field(object, "extractorVersion", "ingest", 1, None)?,
            change_reason: string_field(object, "changeReason", "ingest", 1, Some(256))?,
            candidate,
            candidates,
            dedupe,
            status: enum_field(object, "status", "ingest", IngestStatus::parse)?,
            lease_until: opt_int_field(object, "leaseUntil", "ingest", Some(0))?,
            attempt: int_field(object, "attempt", "ingest", Some(0))?,
            next_attempt_at: opt_int_field(object, "nextAttemptAt", "ingest", Some(0))?,
            result_revision_id: opt_string_field(object, "resultRevisionId", "ingest", 0, None)?,
            error: opt_string_field(object, "error", "ingest", 0, Some(512))?,
        })
    }

    /// Serialize with the contract's camelCase field names.
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "operationId", &self.operation_id);
        put_str(&mut map, "tenantId", &self.tenant_id);
        put_str(&mut map, "sourceRef", &self.source_ref);
        put_str(&mut map, "extractorVersion", &self.extractor_version);
        put_str(&mut map, "changeReason", &self.change_reason);
        put_opt_json(&mut map, "candidate", self.candidate.as_ref(), |v| {
            v.to_json()
        });
        if let Some(values) = &self.candidates {
            map.insert(
                "candidates".to_owned(),
                Value::Array(values.iter().map(|v| v.to_json()).collect()),
            );
        }
        put_opt_json(&mut map, "dedupe", self.dedupe.as_ref(), |v| v.to_json());
        put_str(&mut map, "status", self.status.as_str());
        if let Some(value) = self.lease_until {
            map.insert("leaseUntil".to_owned(), Value::from(value));
        }
        map.insert("attempt".to_owned(), Value::from(self.attempt));
        if let Some(value) = self.next_attempt_at {
            map.insert("nextAttemptAt".to_owned(), Value::from(value));
        }
        put_opt_str(
            &mut map,
            "resultRevisionId",
            self.result_revision_id.as_deref(),
        );
        put_opt_str(&mut map, "error", self.error.as_deref());
        Value::Object(map)
    }

    /// Enforce ingest field bounds.
    pub fn validate(&self) -> LedgerResult<()> {
        Self::from_json(&self.to_json()).map(|_| ())
    }
}

/// A no-body erasure rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErasureRule {
    pub rule_id: String,
    pub target_type: ErasureTargetType,
    pub target_id: String,
    pub reason: String,
    pub created_at: i64,
}

impl ErasureRule {
    /// Parse and validate one erasure rule.
    pub fn from_json(value: &Value) -> LedgerResult<Self> {
        let object = object(value, "erasureRule")?;
        Ok(Self {
            rule_id: string_field(object, "ruleId", "erasureRule", 1, None)?,
            target_type: enum_field(object, "targetType", "erasureRule", ErasureTargetType::parse)?,
            target_id: string_field(object, "targetId", "erasureRule", 1, None)?,
            reason: string_field(object, "reason", "erasureRule", 0, Some(256))?,
            created_at: int_field(object, "createdAt", "erasureRule", Some(0))?,
        })
    }

    /// Serialize with the contract's camelCase field names.
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "ruleId", &self.rule_id);
        put_str(&mut map, "targetType", self.target_type.as_str());
        put_str(&mut map, "targetId", &self.target_id);
        put_str(&mut map, "reason", &self.reason);
        map.insert("createdAt".to_owned(), Value::from(self.created_at));
        Value::Object(map)
    }

    /// Enforce erasure-rule bounds.
    pub fn validate(&self) -> LedgerResult<()> {
        Self::from_json(&self.to_json()).map(|_| ())
    }
}

/// One language-tagged alias row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AliasRecord {
    pub tenant_id: String,
    pub workspace_id: String,
    pub owner_id: String,
    pub subject_key: String,
    pub facet_key: String,
    pub text: String,
    pub lang: String,
    pub kind: AliasKind,
    pub normalized: String,
    pub source_ref: String,
    pub change_reason: String,
    pub status: AliasStatus,
    pub created_at: i64,
    pub retired_at: Option<i64>,
}

impl AliasRecord {
    /// Parse and validate one alias record.
    pub fn from_json(value: &Value) -> LedgerResult<Self> {
        let object = object(value, "alias")?;
        Ok(Self {
            tenant_id: string_field(object, "tenantId", "alias", 1, None)?,
            workspace_id: string_field(object, "workspaceId", "alias", 1, None)?,
            owner_id: string_field(object, "ownerId", "alias", 1, None)?,
            subject_key: string_field(object, "subjectKey", "alias", 1, Some(128))?,
            facet_key: string_field(object, "facetKey", "alias", 0, Some(128))?,
            text: string_field(object, "text", "alias", 1, Some(256))?,
            lang: string_field(object, "lang", "alias", 1, Some(35))?,
            kind: enum_field(object, "kind", "alias", AliasKind::parse)?,
            normalized: string_field(object, "normalized", "alias", 1, Some(256))?,
            source_ref: string_field(object, "sourceRef", "alias", 1, None)?,
            change_reason: string_field(object, "changeReason", "alias", 1, Some(256))?,
            status: enum_field(object, "status", "alias", AliasStatus::parse)?,
            created_at: int_field(object, "createdAt", "alias", Some(0))?,
            retired_at: opt_int_field(object, "retiredAt", "alias", Some(0))?,
        })
    }

    /// Serialize with the contract's camelCase field names.
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "tenantId", &self.tenant_id);
        put_str(&mut map, "workspaceId", &self.workspace_id);
        put_str(&mut map, "ownerId", &self.owner_id);
        put_str(&mut map, "subjectKey", &self.subject_key);
        put_str(&mut map, "facetKey", &self.facet_key);
        put_str(&mut map, "text", &self.text);
        put_str(&mut map, "lang", &self.lang);
        put_str(&mut map, "kind", self.kind.as_str());
        put_str(&mut map, "normalized", &self.normalized);
        put_str(&mut map, "sourceRef", &self.source_ref);
        put_str(&mut map, "changeReason", &self.change_reason);
        put_str(&mut map, "status", self.status.as_str());
        map.insert("createdAt".to_owned(), Value::from(self.created_at));
        if let Some(value) = self.retired_at {
            map.insert("retiredAt".to_owned(), Value::from(value));
        }
        Value::Object(map)
    }

    /// Enforce alias field bounds.
    pub fn validate(&self) -> LedgerResult<()> {
        Self::from_json(&self.to_json()).map(|_| ())
    }
}

/// A versioned facet definition for one object type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacetSchemaRecord {
    pub object_type: String,
    pub facet_id: String,
    pub data_type: ValueType,
    pub unit: Option<String>,
    pub sensitivity: Sensitivity,
    pub visibility_layer: VisibilityLayer,
    pub default_visible: bool,
    pub version: i64,
}

impl FacetSchemaRecord {
    /// Parse and validate one facet schema record.
    pub fn from_json(value: &Value) -> LedgerResult<Self> {
        let object = object(value, "facetSchema")?;
        Ok(Self {
            object_type: string_field(object, "objectType", "facetSchema", 1, Some(128))?,
            facet_id: string_field(object, "facetId", "facetSchema", 1, Some(128))?,
            data_type: enum_field(object, "dataType", "facetSchema", ValueType::parse)?,
            unit: opt_string_field(object, "unit", "facetSchema", 0, Some(64))?,
            sensitivity: enum_field(object, "sensitivity", "facetSchema", Sensitivity::parse)?,
            visibility_layer: enum_field(
                object,
                "visibilityLayer",
                "facetSchema",
                VisibilityLayer::parse,
            )?,
            default_visible: bool_field(object, "defaultVisible", "facetSchema")?,
            version: int_field(object, "version", "facetSchema", Some(1))?,
        })
    }

    /// Serialize with the contract's camelCase field names.
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "objectType", &self.object_type);
        put_str(&mut map, "facetId", &self.facet_id);
        put_str(&mut map, "dataType", self.data_type.as_str());
        put_opt_str(&mut map, "unit", self.unit.as_deref());
        put_str(&mut map, "sensitivity", self.sensitivity.as_str());
        put_str(
            &mut map,
            "visibilityLayer",
            self.visibility_layer.as_str(),
        );
        map.insert(
            "defaultVisible".to_owned(),
            Value::Bool(self.default_visible),
        );
        map.insert("version".to_owned(), Value::from(self.version));
        Value::Object(map)
    }

    /// Enforce facet-schema bounds.
    pub fn validate(&self) -> LedgerResult<()> {
        Self::from_json(&self.to_json()).map(|_| ())
    }
}

/// A batch of records for one transaction (fixture loading and migration handoff).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LedgerBatch {
    pub roots: Vec<RootRecord>,
    pub revisions: Vec<RevisionRecord>,
    pub ingest: Vec<IngestRecord>,
    pub erasure_rules: Vec<ErasureRule>,
    pub facet_schemas: Vec<FacetSchemaRecord>,
    pub aliases: Vec<AliasRecord>,
}

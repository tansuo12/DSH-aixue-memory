// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 轻量声明式 schema 引擎：字段类型、默认值、范围、枚举、未知键与嵌套对象校验。
//!
//! 只覆盖配置契约需要的 JSON 形态，不引入 YAML/JS 引擎，也不执行任何用户输入。

use serde_json::{Map, Number, Value};

use crate::error::{ConfigErrorCode, ConfigIssue};

/// 字段允许的 JSON 形态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    Bool,
    Int,
    Number,
    String,
    Enum(&'static [&'static str]),
    EnumArray(&'static [&'static str]),
    Object,
}

/// 默认值声明。`None` 表示契约中“未配置为 undefined”的字段。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DefaultSpec {
    None,
    Bool(bool),
    Int(i64),
    Number(f64),
    Str(&'static str),
    StrArray(&'static [&'static str]),
}

impl DefaultSpec {
    pub fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }
}

/// 单个字段的校验规格。
#[derive(Debug, Clone, Copy)]
pub struct FieldSpec {
    pub name: &'static str,
    pub kind: FieldKind,
    pub default: DefaultSpec,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub required: bool,
    pub secret: bool,
}

pub const fn bool_field(name: &'static str, default: Option<bool>) -> FieldSpec {
    FieldSpec {
        name,
        kind: FieldKind::Bool,
        default: match default {
            Some(value) => DefaultSpec::Bool(value),
            None => DefaultSpec::None,
        },
        min: None,
        max: None,
        required: false,
        secret: false,
    }
}

pub const fn required_bool_field(name: &'static str) -> FieldSpec {
    FieldSpec {
        name,
        kind: FieldKind::Bool,
        default: DefaultSpec::None,
        min: None,
        max: None,
        required: true,
        secret: false,
    }
}

pub const fn int_field(
    name: &'static str,
    default: Option<i64>,
    min: Option<f64>,
    max: Option<f64>,
) -> FieldSpec {
    FieldSpec {
        name,
        kind: FieldKind::Int,
        default: match default {
            Some(value) => DefaultSpec::Int(value),
            None => DefaultSpec::None,
        },
        min,
        max,
        required: false,
        secret: false,
    }
}

pub const fn number_field(
    name: &'static str,
    default: Option<f64>,
    min: Option<f64>,
    max: Option<f64>,
) -> FieldSpec {
    FieldSpec {
        name,
        kind: FieldKind::Number,
        default: match default {
            Some(value) => DefaultSpec::Number(value),
            None => DefaultSpec::None,
        },
        min,
        max,
        required: false,
        secret: false,
    }
}

pub const fn string_field(name: &'static str, default: Option<&'static str>) -> FieldSpec {
    FieldSpec {
        name,
        kind: FieldKind::String,
        default: match default {
            Some(value) => DefaultSpec::Str(value),
            None => DefaultSpec::None,
        },
        min: None,
        max: None,
        required: false,
        secret: false,
    }
}

pub const fn required_string_field(name: &'static str) -> FieldSpec {
    FieldSpec {
        name,
        kind: FieldKind::String,
        default: DefaultSpec::None,
        min: None,
        max: None,
        required: true,
        secret: false,
    }
}

pub const fn secret_string_field(name: &'static str) -> FieldSpec {
    FieldSpec {
        name,
        kind: FieldKind::String,
        default: DefaultSpec::None,
        min: None,
        max: None,
        required: false,
        secret: true,
    }
}

pub const fn enum_field(
    name: &'static str,
    values: &'static [&'static str],
    default: Option<&'static str>,
) -> FieldSpec {
    FieldSpec {
        name,
        kind: FieldKind::Enum(values),
        default: match default {
            Some(value) => DefaultSpec::Str(value),
            None => DefaultSpec::None,
        },
        min: None,
        max: None,
        required: false,
        secret: false,
    }
}

pub const fn enum_array_field(
    name: &'static str,
    values: &'static [&'static str],
    default: &'static [&'static str],
) -> FieldSpec {
    FieldSpec {
        name,
        kind: FieldKind::EnumArray(values),
        default: DefaultSpec::StrArray(default),
        min: None,
        max: None,
        required: false,
        secret: false,
    }
}

/// 嵌套对象规格（如 `scope`、`embedding`）。嵌套字段目前均为标量/枚举。
#[derive(Debug, Clone, Copy)]
pub struct NestedSpec {
    pub name: &'static str,
    pub required: bool,
    pub fields: &'static [FieldSpec],
}

/// 完整对象校验：返回应用默认值后的规范化对象；错误累积到 `issues`。
pub fn validate_object(
    fields: &'static [FieldSpec],
    nested: &'static [NestedSpec],
    raw: &Value,
    base_path: &str,
    issues: &mut Vec<ConfigIssue>,
) -> Map<String, Value> {
    let mut resolved = Map::new();
    let Some(object) = raw.as_object() else {
        issues.push(ConfigIssue::new(
            ConfigErrorCode::ConfigFieldType,
            base_path,
            "expected a JSON object",
        ));
        return resolved;
    };

    for key in object.keys() {
        let known_field = fields.iter().any(|spec| spec.name == key);
        let known_nested = nested.iter().any(|spec| spec.name == key);
        if !known_field && !known_nested {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldUnknown,
                join_path(base_path, key),
                "unknown configuration key",
            ));
        }
    }

    for spec in fields {
        let path = join_path(base_path, spec.name);
        match object.get(spec.name) {
            Some(value) => match validate_scalar(spec, value, &path, issues) {
                Some(normalized) => {
                    resolved.insert(spec.name.to_string(), normalized);
                }
                None => {}
            },
            None => {
                if spec.required {
                    issues.push(ConfigIssue::new(
                        ConfigErrorCode::ConfigFieldRequired,
                        path,
                        "required configuration field is missing",
                    ));
                } else if let Some(value) = default_to_value(spec.default) {
                    resolved.insert(spec.name.to_string(), value);
                }
            }
        }
    }

    for nested_spec in nested {
        let path = join_path(base_path, nested_spec.name);
        match object.get(nested_spec.name) {
            Some(value) => {
                let nested_map =
                    validate_object(nested_spec.fields, &[], value, &path, issues);
                resolved.insert(nested_spec.name.to_string(), Value::Object(nested_map));
            }
            None => {
                if nested_spec.required {
                    issues.push(ConfigIssue::new(
                        ConfigErrorCode::ConfigFieldRequired,
                        path,
                        "required configuration object is missing",
                    ));
                }
            }
        }
    }

    resolved
}

/// 校验单个标量/枚举/数组字段，返回规范化值；失败时记录问题并返回 `None`。
pub fn validate_scalar(
    spec: &FieldSpec,
    value: &Value,
    path: &str,
    issues: &mut Vec<ConfigIssue>,
) -> Option<Value> {
    match spec.kind {
        FieldKind::Bool => match value {
            Value::Bool(current) => Some(Value::Bool(*current)),
            _ => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldType,
                    path,
                    "expected a boolean",
                ));
                None
            }
        },
        FieldKind::Int => match value {
            Value::Number(number) => {
                let Some(raw) = number.as_f64() else {
                    issues.push(ConfigIssue::new(
                        ConfigErrorCode::ConfigFieldType,
                        path,
                        "expected an integer",
                    ));
                    return None;
                };
                if !raw.is_finite() || raw.fract() != 0.0 || !(-9_007_199_254_740_991.0..=9_007_199_254_740_991.0).contains(&raw) {
                    issues.push(ConfigIssue::new(
                        ConfigErrorCode::ConfigFieldStep,
                        path,
                        "expected an integer (step 1)",
                    ));
                    return None;
                }
                if let Some(min) = spec.min {
                    if raw < min {
                        issues.push(ConfigIssue::new(
                            ConfigErrorCode::ConfigFieldRange,
                            path,
                            format!("value must be >= {}", format_bound(min)),
                        ));
                        return None;
                    }
                }
                if let Some(max) = spec.max {
                    if raw > max {
                        issues.push(ConfigIssue::new(
                            ConfigErrorCode::ConfigFieldRange,
                            path,
                            format!("value must be <= {}", format_bound(max)),
                        ));
                        return None;
                    }
                }
                Some(Value::Number(Number::from(raw as i64)))
            }
            _ => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldType,
                    path,
                    "expected an integer",
                ));
                None
            }
        },
        FieldKind::Number => match value {
            Value::Number(number) => {
                let Some(raw) = number.as_f64() else {
                    issues.push(ConfigIssue::new(
                        ConfigErrorCode::ConfigFieldType,
                        path,
                        "expected a finite number",
                    ));
                    return None;
                };
                if !raw.is_finite() {
                    issues.push(ConfigIssue::new(
                        ConfigErrorCode::ConfigFieldType,
                        path,
                        "expected a finite number",
                    ));
                    return None;
                }
                if let Some(min) = spec.min {
                    if raw < min {
                        issues.push(ConfigIssue::new(
                            ConfigErrorCode::ConfigFieldRange,
                            path,
                            format!("value must be >= {}", format_bound(min)),
                        ));
                        return None;
                    }
                }
                if let Some(max) = spec.max {
                    if raw > max {
                        issues.push(ConfigIssue::new(
                            ConfigErrorCode::ConfigFieldRange,
                            path,
                            format!("value must be <= {}", format_bound(max)),
                        ));
                        return None;
                    }
                }
                Some(canonical_number(raw))
            }
            _ => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldType,
                    path,
                    "expected a number",
                ));
                None
            }
        },
        FieldKind::String => match value {
            Value::String(_) => Some(value.clone()),
            _ => {
                let message = if spec.secret {
                    "expected a string reference"
                } else {
                    "expected a string"
                };
                issues.push(ConfigIssue::new(ConfigErrorCode::ConfigFieldType, path, message));
                None
            }
        },
        FieldKind::Enum(allowed) => match value {
            Value::String(current) if allowed.contains(&current.as_str()) => Some(value.clone()),
            Value::String(_) => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldEnum,
                    path,
                    format!("value must be one of: {}", allowed.join(", ")),
                ));
                None
            }
            _ => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldType,
                    path,
                    "expected a string enum value",
                ));
                None
            }
        },
        FieldKind::EnumArray(allowed) => match value {
            Value::Array(items) => {
                let mut normalized = Vec::with_capacity(items.len());
                let mut failed = false;
                for (index, item) in items.iter().enumerate() {
                    let item_path = format!("{path}[{index}]");
                    match item {
                        Value::String(current) if allowed.contains(&current.as_str()) => {
                            normalized.push(Value::String(current.clone()));
                        }
                        Value::String(_) => {
                            issues.push(ConfigIssue::new(
                                ConfigErrorCode::ConfigFieldEnum,
                                item_path,
                                format!("value must be one of: {}", allowed.join(", ")),
                            ));
                            failed = true;
                        }
                        _ => {
                            issues.push(ConfigIssue::new(
                                ConfigErrorCode::ConfigFieldType,
                                item_path,
                                "expected a string enum value",
                            ));
                            failed = true;
                        }
                    }
                }
                if failed {
                    None
                } else {
                    Some(Value::Array(normalized))
                }
            }
            _ => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldType,
                    path,
                    "expected an array of enum values",
                ));
                None
            }
        },
        FieldKind::Object => match value {
            Value::Object(_) => Some(value.clone()),
            _ => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldType,
                    path,
                    "expected a JSON object",
                ));
                None
            }
        },
    }
}

/// 拼接字段路径，保持 `$` 根与点分路径一致。
pub fn join_path(base: &str, name: &str) -> String {
    if base.is_empty() || base == "$" {
        name.to_string()
    } else {
        format!("{base}.{name}")
    }
}

pub fn default_to_value(default: DefaultSpec) -> Option<Value> {
    match default {
        DefaultSpec::None => None,
        DefaultSpec::Bool(value) => Some(Value::Bool(value)),
        DefaultSpec::Int(value) => Some(Value::Number(Number::from(value))),
        DefaultSpec::Number(value) => Some(canonical_number(value)),
        DefaultSpec::Str(value) => Some(Value::String(value.to_string())),
        DefaultSpec::StrArray(values) => Some(Value::Array(
            values
                .iter()
                .map(|item| Value::String((*item).to_string()))
                .collect(),
        )),
    }
}

fn canonical_number(value: f64) -> Value {
    if value.is_finite()
        && value.fract() == 0.0
        && (-9_007_199_254_740_991.0..=9_007_199_254_740_991.0).contains(&value)
    {
        Value::Number(Number::from(value as i64))
    } else {
        Number::from_f64(value)
            .map(Value::Number)
            .unwrap_or(Value::Null)
    }
}

fn format_bound(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

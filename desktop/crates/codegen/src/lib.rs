//! Turns the gateway's OpenAPI document into the desktop client's Rust: one struct or enum per
//! schema (`models.rs`) and one method per operation (`api.rs`).
//!
//! It knows exactly the shapes utoipa writes for this gateway and stops with an error on any other,
//! so a new shape is a decision here and not a silent `serde_json::Value` in the app.

use std::fmt::Write as _;

use anyhow::{Context as _, Result, bail};
use serde_json::{Map, Value};

const HEAD: &str =
    "// Written by sdi-client-codegen from contracts/openapi.json. Do not edit: run scripts/api-contract.sh.\n";
const METHODS: [&str; 5] = ["get", "post", "put", "patch", "delete"];

/// The two generated files.
pub struct Generated {
    pub models: String,
    pub api: String,
}

/// Reads an OpenAPI document and writes both files' text (unformatted: rustfmt runs after).
pub fn generate(openapi: &str) -> Result<Generated> {
    let doc: Value = serde_json::from_str(openapi).context("openapi.json is not JSON")?;
    Ok(Generated {
        models: models(&doc)?,
        api: api(&doc)?,
    })
}

// ---------------------------------------------------------------------------------------- models

fn models(doc: &Value) -> Result<String> {
    let schemas = doc["components"]["schemas"]
        .as_object()
        .context("no components.schemas")?;
    let mut out = String::from(HEAD);
    out.push_str("use std::collections::BTreeMap;\n\nuse chrono::{DateTime, Utc};\nuse serde::{Deserialize, Serialize};\nuse serde_json::Value;\n");
    for (name, schema) in schemas {
        out.push('\n');
        if let Some(values) = schema["enum"].as_array() {
            write_enum(&mut out, name, schema, values)?;
        } else if schema["type"] == "object" || schema.get("properties").is_some() {
            write_struct(&mut out, name, schema).with_context(|| format!("schema {name}"))?;
        } else {
            bail!("schema {name}: neither an enum nor an object");
        }
    }
    out.push_str(HUMANIZE);
    Ok(out)
}

/// `waiting_for_approval` as "Waiting for approval", for the words of every enum.
const HUMANIZE: &str = r#"
/// A word of the API as a person reads it: `waiting_for_approval` is "Waiting for approval".
pub fn humanize(word: &str) -> String {
    let mut text = word.replace(['_', '-'], " ");
    if let Some(first) = text.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    text
}
"#;

fn write_enum(out: &mut String, name: &str, schema: &Value, values: &[Value]) -> Result<()> {
    out.push_str("string_enum! {\n");
    write_doc(out, schema, "    ");
    writeln!(out, "    pub enum {name} {{")?;
    for value in values {
        let value = value
            .as_str()
            .with_context(|| format!("enum {name}: a value is not text"))?;
        writeln!(out, "        {} = {value:?},", pascal(value))?;
    }
    out.push_str("    }\n}\n");
    Ok(())
}

fn write_struct(out: &mut String, name: &str, schema: &Value) -> Result<()> {
    write_doc(out, schema, "");
    out.push_str("#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]\n#[serde(default)]\n");
    writeln!(out, "pub struct {name} {{")?;
    let empty = Map::new();
    let properties = schema["properties"].as_object().unwrap_or(&empty);
    let required: Vec<&str> = schema["required"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    for (key, property) in properties {
        let (kind, nullable) = type_of(property).with_context(|| format!("property {key}"))?;
        write_doc(out, property, "    ");
        let field = field(key);
        let bare = field.trim_start_matches("r#");
        let optional = nullable || !required.contains(&key.as_str());
        let mut serde = Vec::new();
        if bare != key {
            serde.push(format!("rename = {key:?}"));
        }
        if optional {
            serde.push("skip_serializing_if = \"Option::is_none\"".into());
        }
        if !serde.is_empty() {
            writeln!(out, "    #[serde({})]", serde.join(", "))?;
        }
        if optional {
            writeln!(out, "    pub {field}: Option<{kind}>,")?;
        } else {
            writeln!(out, "    pub {field}: {kind},")?;
        }
    }
    out.push_str("}\n");
    Ok(())
}

/// The Rust type of a schema, and whether it may be null.
fn type_of(schema: &Value) -> Result<(String, bool)> {
    if let Some(name) = reference(schema) {
        return Ok((name.to_owned(), false));
    }
    if let Some(choices) = schema["oneOf"].as_array() {
        let mut named = choices.iter().filter(|c| c["type"] != "null");
        return match (named.next(), named.next()) {
            (Some(one), None) => Ok((type_of(one)?.0, true)),
            _ => bail!("oneOf is only known as a type or null: {schema}"),
        };
    }
    let (kind, nullable) = match &schema["type"] {
        Value::String(kind) => (kind.as_str(), false),
        Value::Array(kinds) => {
            let kind = kinds.iter().filter_map(Value::as_str).find(|k| *k != "null");
            (
                kind.context("a type list with only null")?,
                kinds.iter().any(|k| k == "null"),
            )
        }
        Value::Null => return Ok(("Value".into(), false)),
        other => bail!("unknown type {other}"),
    };
    let format = schema["format"].as_str().unwrap_or_default();
    let kind = match (kind, format) {
        ("string", "date-time") => "DateTime<Utc>".to_owned(),
        ("string", _) => "String".to_owned(),
        ("boolean", _) => "bool".to_owned(),
        ("number", _) => "f64".to_owned(),
        // Everything the gateway counts fits: u32 and u64 come as int32 and int64 with a minimum.
        ("integer", _) => "i64".to_owned(),
        ("array", _) => format!("Vec<{}>", type_of(&schema["items"])?.0),
        ("object", _) => match schema.get("additionalProperties") {
            Some(value @ Value::Object(_)) => format!("BTreeMap<String, {}>", type_of(value)?.0),
            _ => "Value".to_owned(),
        },
        other => bail!("unknown type {other:?}"),
    };
    Ok((kind, nullable))
}

fn reference(schema: &Value) -> Option<&str> {
    schema["$ref"].as_str()?.strip_prefix("#/components/schemas/")
}

// ------------------------------------------------------------------------------------------- api

fn api(doc: &Value) -> Result<String> {
    let paths = doc["paths"].as_object().context("no paths")?;
    let mut queries = String::new();
    let mut methods = String::new();
    for (path, operations) in paths {
        let Some(path) = path.strip_prefix("/api/v1") else {
            bail!("{path} is outside /api/v1")
        };
        for method in METHODS {
            let Some(operation) = operations.get(method) else {
                continue;
            };
            let id = operation["operationId"]
                .as_str()
                .with_context(|| format!("{method} {path}: no operationId"))?;
            operation_method(&mut queries, &mut methods, method, path, id, operation)
                .with_context(|| format!("{method} {path}"))?;
        }
    }
    let mut out = String::from(HEAD);
    out.push_str(
        "use chrono::{DateTime, Utc};\n\nuse crate::http::{Client, Query, Result, seg};\nuse crate::models::*;\n",
    );
    out.push_str(&queries);
    out.push_str("\nimpl Client {\n");
    out.push_str(&methods);
    out.push_str("}\n");
    Ok(out)
}

fn operation_method(
    queries: &mut String,
    methods: &mut String,
    method: &str,
    path: &str,
    id: &str,
    operation: &Value,
) -> Result<()> {
    let responses = operation["responses"].as_object().context("no responses")?;
    let Some((_, answer)) = responses.iter().find(|(code, _)| code.starts_with('2')) else {
        // Redirects (sign-in, the GitHub App's setup) are for a browser.
        return Ok(());
    };
    let content = answer["content"].as_object();
    if content.is_some_and(|c| c.contains_key("text/event-stream")) || path.starts_with("/webhooks/") {
        // Streams are read by `events.rs`; webhooks are GitHub's to call.
        return Ok(());
    }
    let answer = match content {
        None => "()".into(),
        Some(content) => match content.get("application/json") {
            Some(json) => type_of(&json["schema"])?.0,
            // A page for a browser.
            None => return Ok(()),
        },
    };

    let mut arguments = Vec::new();
    let mut fields = Vec::new();
    for parameter in operation["parameters"].as_array().into_iter().flatten() {
        let name = parameter["name"].as_str().context("a parameter without a name")?;
        let (kind, _) = type_of(&parameter["schema"])?;
        match parameter["in"].as_str() {
            Some("path") => arguments.push(format!(
                "{}: {}",
                field(name),
                if kind == "String" { "&str" } else { &kind }
            )),
            Some("query") => fields.push((name, kind, parameter["required"] == true, parameter)),
            other => bail!("parameter {name} in {other:?}"),
        }
    }
    let mut target = String::new();
    for part in path.split('/').skip(1) {
        match part.strip_prefix('{').and_then(|p| p.strip_suffix('}')) {
            Some(name) => write!(target, "/{{{}}}", field(name).trim_start_matches("r#"))?,
            None => write!(target, "/{part}")?,
        }
    }
    let names: Vec<String> = path
        .split('/')
        .filter_map(|p| p.strip_prefix('{')?.strip_suffix('}'))
        .map(|name| {
            let field = field(name);
            let bare = field.trim_start_matches("r#");
            format!("{bare} = seg({field})")
        })
        .collect();
    let target = if names.is_empty() {
        format!("{target:?}")
    } else {
        format!("&format!({target:?}, {})", names.join(", "))
    };

    let query = if fields.is_empty() {
        "Query::none()".to_owned()
    } else {
        let name = format!("{}Query", pascal(id));
        write_query(queries, &name, id, &fields)?;
        arguments.push(format!("query: &{name}"));
        "query.pairs()".to_owned()
    };
    let body = match operation.get("requestBody") {
        Some(body) => {
            let name = reference(&body["content"]["application/json"]["schema"]).context("the body is not a schema")?;
            arguments.push(format!("body: &{name}"));
            "Some(body)"
        }
        None => "None::<&()>",
    };

    let mut doc = operation["summary"]
        .as_str()
        .or(operation["description"].as_str())
        .unwrap_or_default()
        .to_owned();
    doc.truncate(doc.find("\n\n").unwrap_or(doc.len()));
    let _ = writeln!(methods, "    /// `{} {path}`", method.to_uppercase());
    for line in doc.lines().filter(|l| !l.trim().is_empty()) {
        let _ = writeln!(methods, "    /// {}", line.trim());
    }
    let arguments: String = arguments.iter().map(|a| format!(", {a}")).collect();
    let _ = writeln!(
        methods,
        "    pub fn {id}(&self{arguments}) -> Result<{answer}> {{\n        self.send({:?}, {target}, {query}, {body})\n    }}\n",
        method.to_uppercase()
    );
    Ok(())
}

fn write_query(out: &mut String, name: &str, id: &str, fields: &[(&str, String, bool, &Value)]) -> Result<()> {
    writeln!(out, "\n/// What [`Client::{id}`] can be asked for.")?;
    writeln!(out, "#[derive(Debug, Clone, Default, PartialEq)]\npub struct {name} {{")?;
    for (key, kind, required, parameter) in fields {
        write_doc(out, parameter, "    ");
        let field = field(key);
        if *required {
            writeln!(out, "    pub {field}: {kind},")?;
        } else {
            writeln!(out, "    pub {field}: Option<{kind}>,")?;
        }
    }
    writeln!(
        out,
        "}}\n\nimpl {name} {{\n    fn pairs(&self) -> Query {{\n        Query::none()"
    )?;
    for (key, _, required, _) in fields {
        let field = field(key);
        let value = if *required {
            format!("Some(&self.{field})")
        } else {
            format!("self.{field}.as_ref()")
        };
        writeln!(out, "            .with({key:?}, {value})")?;
    }
    out.push_str("    }\n}\n");
    Ok(())
}

// ----------------------------------------------------------------------------------------- words

fn write_doc(out: &mut String, schema: &Value, indent: &str) {
    let Some(text) = schema["description"].as_str() else {
        return;
    };
    for line in text.lines() {
        let line = line.trim_end();
        // Brackets that are no links in rustdoc.
        let _ = writeln!(out, "{indent}///{}{line}", if line.is_empty() { "" } else { " " });
    }
}

/// `camelCase` or `kebab-case` as a Rust field, raw where it is a keyword.
fn field(key: &str) -> String {
    let mut out = String::new();
    let mut previous = '_';
    for c in key.chars() {
        if c.is_ascii_uppercase() {
            if previous.is_ascii_lowercase() || previous.is_ascii_digit() {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(if c.is_ascii_alphanumeric() { c } else { '_' });
        }
        previous = c;
    }
    match out.as_str() {
        "type" | "ref" | "use" | "match" | "impl" | "move" | "in" | "loop" | "mod" | "where" | "async" => {
            format!("r#{out}")
        }
        _ => out,
    }
}

/// `waiting_for_approval`, `deploy.staging` or `list_projects` as a Rust type or variant.
fn pascal(value: &str) -> String {
    let mut out = String::new();
    let mut upper = true;
    for c in value.chars() {
        if !c.is_ascii_alphanumeric() {
            upper = true;
            continue;
        }
        if out.is_empty() && c.is_ascii_digit() {
            out.push('N');
        }
        out.push(if upper { c.to_ascii_uppercase() } else { c });
        upper = false;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_become_rust_names() {
        assert_eq!(field("repoFullName"), "repo_full_name");
        assert_eq!(field("type"), "r#type");
        assert_eq!(field("installation_id"), "installation_id");
        assert_eq!(field("p95Ms"), "p95_ms");
        assert_eq!(pascal("waiting_for_approval"), "WaitingForApproval");
        assert_eq!(pascal("deploy.staging"), "DeployStaging");
        assert_eq!(pascal("2fa"), "N2fa");
    }

    #[test]
    fn an_unknown_shape_is_an_error_and_not_a_guess() {
        let doc = r#"{"paths":{},"components":{"schemas":{"X":{"type":"object","properties":{"a":
            {"oneOf":[{"type":"string"},{"type":"integer"}]}}}}}}"#;
        let error = generate(doc).err().map(|e| format!("{e:#}")).unwrap_or_default();
        assert!(error.contains("schema X") && error.contains("property a"), "{error}");
    }
}

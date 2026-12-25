//! The values that are not one text: lists, texts in languages and structures, and what the property
//! table says of them (ADR 0032 §4 H2, Q-E28, Q-E31).

use std::collections::HashSet;

use super::change::{ChangeRefusal, key_of};
use super::xml::is_allowed;
use super::{ArrayKind, NAMESPACES};
use crate::properties::{self, FieldDef, ListKind, Occurrence, StructDef, ValueKind};

/// A new value of a property or a field. It must be of the kind the property table gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NewValue {
    Text(String),
    /// A list of texts, in the order it is to have.
    List(Vec<String>),
    /// Texts, each after its language. At the top, a language that is not given stays as it is;
    /// inside a structure it goes.
    Languages(Vec<(String, String)>),
    /// The fields RawStride knows that the structure is to have. Those it does not know stay.
    Structure(Vec<NewField>),
    /// A list of structures, in the order it is to have.
    Structures(Vec<NewEntry>),
}

/// A field of a structure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewField {
    /// As the property table names it, for example `Iptc4xmpExt:City`.
    pub name: String,
    pub value: FieldValue,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldValue {
    Set(NewValue),
    /// The old field stays byte for byte, whatever its form.
    Kept,
}

/// An entry in a list of structures.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewEntry {
    /// The number of the old entry it comes from, counting every `rdf:li` from 0. An old entry that
    /// no new one comes from goes. Inside an entry the numbers mean the same field of the old entry
    /// that this one's parent comes from.
    pub from: Option<usize>,
    pub fields: Vec<NewField>,
}

/// What the property table says that a value is.
#[derive(Clone, Copy, Debug)]
pub(super) enum Kind {
    Text,
    List(ArrayKind),
    Languages,
    Structure(&'static StructDef),
    Structures(&'static StructDef, ArrayKind),
}

impl Kind {
    /// Why a value of another kind does not fit.
    pub fn refusal(self) -> ChangeRefusal {
        match self {
            Self::Text => ChangeRefusal::OneText,
            Self::List(_) => ChangeRefusal::List,
            Self::Languages => ChangeRefusal::Languages,
            Self::Structure(_) => ChangeRefusal::Structure,
            Self::Structures(..) => ChangeRefusal::Structures,
        }
    }

    fn new(
        kind: ValueKind,
        occurrence: Occurrence,
        list: Option<ListKind>,
    ) -> Result<Self, ChangeRefusal> {
        let array = match list {
            Some(ListKind::Seq) => ArrayKind::Seq,
            Some(ListKind::Bag) | None => ArrayKind::Bag,
        };
        Ok(match (occurrence, kind) {
            (_, ValueKind::Any) => return Err(ChangeRefusal::NotWritten),
            (Occurrence::Multi, ValueKind::LangAlt) => return Err(ChangeRefusal::NotWritten),
            (_, ValueKind::Struct(name)) => {
                let definition = properties::struct_def(name).ok_or(ChangeRefusal::NotWritten)?;
                match occurrence {
                    Occurrence::Single => Self::Structure(definition),
                    Occurrence::Multi => Self::Structures(definition, array),
                }
            }
            (Occurrence::Single, ValueKind::LangAlt) => Self::Languages,
            (Occurrence::Multi, _) => Self::List(array),
            (
                Occurrence::Single,
                ValueKind::Text
                | ValueKind::Date
                | ValueKind::Uri
                | ValueKind::Url
                | ValueKind::Integer
                | ValueKind::Number,
            ) => Self::Text,
        })
    }

    /// The kind of a property. One that the table does not have is one text.
    pub fn of_property(property: &str) -> Result<Self, ChangeRefusal> {
        // Not in the property table.
        if property == "lr:hierarchicalSubject" {
            return Ok(Self::List(ArrayKind::Bag));
        }
        let Some(definition) = properties::property(property) else {
            return Ok(Self::Text);
        };
        if has_any(definition.kind) {
            return Err(ChangeRefusal::NotWritten);
        }
        Self::new(
            definition.kind,
            definition.occurrence,
            properties::list_kind(property),
        )
    }

    pub fn of_field(
        definition: &'static StructDef,
        field: &FieldDef,
    ) -> Result<Self, ChangeRefusal> {
        Self::new(
            field.kind,
            field.occurrence,
            properties::field_list_kind(definition.name, field.xmp_id),
        )
    }
}

/// Whether it is a structure with a field of the kind `Any` somewhere in it: image regions, which
/// RawStride does not write.
fn has_any(kind: ValueKind) -> bool {
    match kind {
        ValueKind::Any => true,
        ValueKind::Struct(name) => properties::struct_def(name)
            .is_some_and(|definition| definition.fields.iter().any(|field| has_any(field.kind))),
        _ => false,
    }
}

/// Whether RawStride reads the field. The table has some that it does not, without a name in
/// ExifTool.
fn is_read(field: &FieldDef) -> bool {
    field.et_tag.is_some_and(|tag| !tag.is_empty())
}

/// The table's field with this name, as the table writes it; `None` for one that RawStride does not
/// know.
pub(super) fn field_named(definition: &StructDef, name: &str) -> Option<&'static FieldDef> {
    let fields: &'static [FieldDef] = definition.fields;
    fields
        .iter()
        .find(|field| field.xmp_id == name && is_read(field))
}

/// The same for a name in the file, given as an address of [`NAMESPACES`] and a name in it.
pub(super) fn field_at(
    definition: &StructDef,
    address: Option<&&'static str>,
    name: &str,
) -> Option<&'static FieldDef> {
    let (prefix, _) = NAMESPACES
        .iter()
        .find(|(_, known)| Some(&known) == address.as_ref())?;
    let fields: &'static [FieldDef] = definition.fields;
    fields.iter().find(|field| {
        field
            .xmp_id
            .split_once(':')
            .is_some_and(|(known, local)| known == *prefix && local == name)
            && is_read(field)
    })
}

pub(super) fn check_text(text: &str) -> Result<(), ChangeRefusal> {
    if text.is_empty() {
        Err(ChangeRefusal::EmptyText)
    } else if !text.chars().all(is_allowed) {
        Err(ChangeRefusal::ForbiddenCharacter)
    } else {
        Ok(())
    }
}

/// Checks what can be said of a value without the file. It goes no deeper than the table's own
/// structures, since every field must be in it.
pub(super) fn check_value(kind: Kind, value: &NewValue) -> Result<(), ChangeRefusal> {
    match (kind, value) {
        (Kind::Text, NewValue::Text(text)) => check_text(text),
        (Kind::List(_), NewValue::List(texts)) => {
            if texts.is_empty() {
                return Err(ChangeRefusal::EmptyList);
            }
            texts.iter().try_for_each(|text| check_text(text))
        }
        (Kind::Languages, NewValue::Languages(texts)) => {
            if texts.is_empty() {
                return Err(ChangeRefusal::EmptyList);
            }
            let mut seen = HashSet::new();
            for (language, text) in texts {
                let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
                if language.is_empty() || !language.bytes().all(is_plain) {
                    return Err(ChangeRefusal::WrongLanguage);
                }
                if !seen.insert(language.to_ascii_lowercase()) {
                    return Err(ChangeRefusal::RepeatedLanguage);
                }
                check_text(text)?;
            }
            Ok(())
        }
        (Kind::Structure(definition), NewValue::Structure(fields)) => {
            check_fields(definition, fields)
        }
        (Kind::Structures(definition, _), NewValue::Structures(entries)) => {
            if entries.is_empty() {
                return Err(ChangeRefusal::EmptyList);
            }
            let mut seen = HashSet::new();
            for entry in entries {
                if entry.from.is_some_and(|number| !seen.insert(number)) {
                    return Err(ChangeRefusal::RepeatedEntry);
                }
                check_fields(definition, &entry.fields)?;
            }
            Ok(())
        }
        (kind, _) => Err(kind.refusal()),
    }
}

fn check_fields(definition: &'static StructDef, fields: &[NewField]) -> Result<(), ChangeRefusal> {
    for (number, field) in fields.iter().enumerate() {
        let known = field_named(definition, &field.name).ok_or(ChangeRefusal::UnknownField)?;
        // Those before are all different and in the table, so they are few.
        if fields
            .iter()
            .take(number)
            .any(|other| other.name == field.name)
        {
            return Err(ChangeRefusal::RepeatedField);
        }
        if let FieldValue::Set(value) = &field.value {
            check_value(Kind::of_field(definition, known)?, value)?;
        }
    }
    Ok(())
}

/// Adds the addresses of the namespaces that the value's fields are named in.
pub(super) fn add_addresses(value: &NewValue, addresses: &mut HashSet<&'static str>) {
    let mut add = |fields: &[NewField]| {
        for field in fields {
            addresses.extend(key_of(&field.name).map(|(address, _)| address));
            if let FieldValue::Set(value) = &field.value {
                add_addresses(value, addresses);
            }
        }
    };
    match value {
        NewValue::Text(_) | NewValue::List(_) | NewValue::Languages(_) => {}
        NewValue::Structure(fields) => add(fields),
        NewValue::Structures(entries) => entries.iter().for_each(|entry| add(&entry.fields)),
    }
}

/// Whether it is the language that every program shows first.
pub(super) fn is_default(language: &str) -> bool {
    language.eq_ignore_ascii_case("x-default")
}

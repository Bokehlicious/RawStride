//! The part of the check that looks into lists, texts in languages and structures. It goes through the
//! old value, the new one and the value asked for side by side, and works out by itself what must
//! stand in each place. What the property table says is read here once more and not taken from
//! `values`, which the writing uses: a fault there is to stop here.

use std::collections::{HashMap, HashSet};

use super::change::key_of;
use super::check::{CheckFault, Same};
use super::values::{FieldValue, NewField, NewValue};
use super::xml::next_attribute;
use super::{
    ArrayKind, AttributePlace, ElementPlace, Field, Item, List, Name, SidecarBuild, Structure,
    StructureForm, Value, Written,
};
use crate::properties::{self, FieldDef, ListKind, StructDef, ValueKind};

const VALUE: CheckFault = CheckFault::Value;
const DETAIL: CheckFault = CheckFault::Detail;

fn need(is_so: bool, fault: CheckFault) -> Result<(), CheckFault> {
    if is_so { Ok(()) } else { Err(fault) }
}

/// What a value must be by the property table.
#[derive(Clone, Copy, Debug)]
pub(super) enum Form {
    Text,
    List(ArrayKind),
    Languages,
    Structure(&'static StructDef),
    Structures(&'static StructDef, ArrayKind),
}

impl Form {
    /// The form of a property; a fault for one that must not be changed.
    pub fn of_property(property: &str) -> Result<Self, CheckFault> {
        if property == "lr:hierarchicalSubject" {
            return Ok(Self::List(ArrayKind::Bag));
        }
        match properties::property(property) {
            Some(table) if holds_any(table.kind) => Err(VALUE),
            Some(table) => Self::new(table.kind, properties::list_kind(property)),
            None => Ok(Self::Text),
        }
    }

    fn of_field(definition: &StructDef, field: &FieldDef) -> Result<Self, CheckFault> {
        let list = properties::field_list_kind(definition.name, field.xmp_id);
        Self::new(field.kind, list)
    }

    /// `list` is `None` for what there is only one of.
    fn new(kind: ValueKind, list: Option<ListKind>) -> Result<Self, CheckFault> {
        let array = list.map(|list| match list {
            ListKind::Seq => ArrayKind::Seq,
            ListKind::Bag => ArrayKind::Bag,
        });
        match (kind, array) {
            (ValueKind::Struct(name), array) => {
                let definition = properties::struct_def(name).ok_or(VALUE)?;
                Ok(array.map_or(Self::Structure(definition), |array| {
                    Self::Structures(definition, array)
                }))
            }
            (ValueKind::LangAlt, None) => Ok(Self::Languages),
            (ValueKind::LangAlt, Some(_)) | (ValueKind::Any, _) => Err(VALUE),
            (_, Some(array)) => Ok(Self::List(array)),
            (_, None) => Ok(Self::Text),
        }
    }
}

/// Whether the table leaves open what stands somewhere in the value.
fn holds_any(kind: ValueKind) -> bool {
    let fields = match kind {
        ValueKind::Struct(name) => properties::struct_def(name).map(|table| table.fields),
        _ => None,
    };
    kind == ValueKind::Any
        || fields
            .unwrap_or_default()
            .iter()
            .any(|field| holds_any(field.kind))
}

/// The structure's field that `is_it` accepts by its name in the table. One without a name in
/// ExifTool is unknown to RawStride.
fn known_field(
    definition: &'static StructDef,
    is_it: impl Fn(&str) -> bool,
) -> Option<&'static FieldDef> {
    definition
        .fields
        .iter()
        .find(|field| !field.et_tag.unwrap_or_default().is_empty() && is_it(field.xmp_id))
}

/// Whether the name in the file is this one of the table: the same address and the same name in it.
fn is_named(build: &SidecarBuild, name: Name, table: &str) -> bool {
    let local = build.local_name(name);
    table.ends_with(local) && key_of(table) == Ok((build.address_number(name.address), local))
}

/// The language that is put first when it is new.
fn is_first(language: &str) -> bool {
    language.eq_ignore_ascii_case("x-default")
}

pub(super) struct Values<'a> {
    same: &'a Same<'a>,
}

impl<'a> Values<'a> {
    pub fn new(same: &'a Same<'a>) -> Self {
        Self { same }
    }

    /// Checks that a value that was not there before is what was asked for, and nothing else.
    pub fn added(&self, form: Form, new: &Value, asked: &NewValue) -> Result<(), CheckFault> {
        match (form, new, asked) {
            (Form::Text, Value::Text(_), NewValue::Text(text)) => {
                need(self.new_text(new).as_ref() == Some(text), VALUE)
            }
            (Form::List(array), Value::List(list), NewValue::List(texts)) => {
                need(list.kind == array, VALUE)?;
                self.texts(list, texts)
            }
            (Form::Languages, Value::List(list), NewValue::Languages(texts)) => {
                need(list.kind == ArrayKind::Alt, VALUE)?;
                self.languages(None, list, texts, false)
            }
            (Form::Structure(definition), Value::Structure(new), NewValue::Structure(asked)) => {
                self.added_structure(definition, new, asked)
            }
            (
                Form::Structures(definition, array),
                Value::List(list),
                NewValue::Structures(asked),
            ) => {
                need(list.kind == array && list.items.len() == asked.len(), VALUE)?;
                for (item, asked) in list.items.iter().zip(asked) {
                    let Value::Structure(new) = &item.value else {
                        return Err(VALUE);
                    };
                    need(asked.from.is_none(), VALUE)?;
                    self.added_structure(definition, new, &asked.fields)?;
                }
                Ok(())
            }
            _ => Err(VALUE),
        }
    }

    /// Checks a value that was there before: it is what was asked for, and what was not to be
    /// changed in it is there as it was.
    pub fn changed(
        &self,
        form: Form,
        (old, old_written): (&Value, Written),
        (new, new_written): (&Value, Written),
        asked: &NewValue,
        at_top: bool,
    ) -> Result<(), CheckFault> {
        let (old_own, new_own) = match (old_written, new_written) {
            (Written::Element(old), Written::Element(new)) => (old, new),
            (Written::Attribute(old_place), Written::Attribute(new_place)) => {
                let is_same = self.same.part(old_place.name(), new_place.name());
                need(is_same, DETAIL)?;
                return match (form, asked) {
                    (Form::Text, NewValue::Text(text)) => {
                        need(self.new_text(new).as_ref() == Some(text), VALUE)
                    }
                    _ => Err(VALUE),
                };
            }
            _ => return Err(DETAIL),
        };
        // The attributes of its own element are looked at below when they are its fields.
        let has_fields = match old {
            Value::Structure(old) => matches!(old.form, StructureForm::Attributes),
            Value::Text(_) | Value::List(_) => false,
        };
        if !has_fields {
            need(self.same_tag(old_own, new_own, &[], &[], false), DETAIL)?;
        }
        match (form, old, new, asked) {
            (Form::Text, Value::Text(_), Value::Text(_), NewValue::Text(text)) => {
                need(self.new_text(new).as_ref() == Some(text), VALUE)
            }
            (Form::List(_), Value::List(old), Value::List(new), NewValue::List(texts)) => {
                need(old.kind != ArrayKind::Alt, VALUE)?;
                self.same_list(old, new)?;
                self.texts(new, texts)
            }
            (Form::Languages, Value::List(old), Value::List(new), NewValue::Languages(texts)) => {
                need(old.kind == ArrayKind::Alt, VALUE)?;
                self.same_list(old, new)?;
                self.languages(Some(old), new, texts, at_top)
            }
            (
                Form::Structure(definition),
                Value::Structure(old),
                Value::Structure(new),
                NewValue::Structure(asked),
            ) => self.changed_structure(definition, (old_own, old), (new_own, new), asked),
            (
                Form::Structures(definition, _),
                Value::List(old),
                Value::List(new),
                NewValue::Structures(asked),
            ) => {
                need(old.kind != ArrayKind::Alt, VALUE)?;
                self.same_list(old, new)?;
                need(new.items.len() == asked.len(), VALUE)?;
                let mut seen = HashSet::new();
                for (item, asked) in new.items.iter().zip(asked) {
                    let Value::Structure(structure) = &item.value else {
                        return Err(VALUE);
                    };
                    let Some(number) = asked.from else {
                        self.added_structure(definition, structure, &asked.fields)?;
                        continue;
                    };
                    let from = old.items.get(number).filter(|_| seen.insert(number));
                    let from = from.ok_or(VALUE)?;
                    let Value::Structure(old) = &from.value else {
                        return Err(VALUE);
                    };
                    if !matches!(old.form, StructureForm::Attributes) {
                        let tags = self.same_tag(from.element, item.element, &[], &[], false);
                        need(tags, DETAIL)?;
                    }
                    let old = (from.element, old);
                    let new = (item.element, structure);
                    self.changed_structure(definition, old, new, &asked.fields)?;
                }
                Ok(())
            }
            _ => Err(VALUE),
        }
    }

    fn new_text(&self, value: &Value) -> Option<String> {
        match value {
            Value::Text(text) => self.same.new.value(*text).map(|text| text.into_owned()),
            Value::List(_) | Value::Structure(_) => None,
        }
    }

    fn texts(&self, list: &List, asked: &[String]) -> Result<(), CheckFault> {
        let is_so = list.items.len() == asked.len()
            && list
                .items
                .iter()
                .zip(asked)
                .all(|(item, asked)| self.new_text(&item.value).as_ref() == Some(asked));
        need(is_so, VALUE)
    }

    fn same_list(&self, old: &List, new: &List) -> Result<(), CheckFault> {
        need(
            old.kind == new.kind && self.same_tag(old.element, new.element, &[], &[], false),
            DETAIL,
        )
    }

    /// The languages in the order they must have: a new `x-default`, the old ones in their order,
    /// and the other new ones in the order asked for. With `at_top` the old ones that were not
    /// asked for are there too, untouched; else they are gone.
    fn languages(
        &self,
        old: Option<&List>,
        new: &List,
        asked: &[(String, String)],
        at_top: bool,
    ) -> Result<(), CheckFault> {
        let build = self.same.old;
        let lower = |build: &SidecarBuild, item: &Item| {
            build
                .language(item)
                .map(|language| language.to_ascii_lowercase())
                .ok_or(VALUE)
        };
        let texts: HashMap<_, _> = asked
            .iter()
            .map(|(language, text)| (language.to_ascii_lowercase(), text))
            .collect();
        // Each is given once, or one of them would go unseen.
        need(texts.len() == asked.len(), VALUE)?;
        let olds = old.map_or(&[][..], |old| &old.items);
        let mut there = HashSet::new();
        for item in olds {
            there.insert(lower(build, item)?);
        }
        let mut items = new.items.iter();
        let is_this = |item: Option<&Item>, language: &str, text: &String| {
            let item = item.ok_or(VALUE)?;
            let found = self.same.new.language(item);
            let is_text = self.new_text(&item.value).as_ref() == Some(text);
            need(found.as_deref() == Some(language) && is_text, VALUE)
        };
        let is_new = |language: &str| !there.contains(&language.to_ascii_lowercase());
        for (language, text) in asked {
            if is_first(language) && is_new(language) {
                is_this(items.next(), language, text)?;
            }
        }
        for old in olds {
            let text = texts.get(&lower(build, old)?);
            if text.is_none() && !at_top {
                continue;
            }
            let new = items.next().ok_or(DETAIL)?;
            let (Some(old_language), Some(new_language)) = (old.language, new.language) else {
                return Err(DETAIL);
            };
            need(
                self.same.part(old_language.whole(), new_language.whole())
                    && self.same_tag(old.element, new.element, &[], &[], false),
                DETAIL,
            )?;
            match text {
                Some(text) => need(self.new_text(&new.value).as_ref() == Some(*text), VALUE)?,
                None => need(
                    self.same.part(old.element.whole(), new.element.whole()),
                    DETAIL,
                )?,
            }
        }
        for (language, text) in asked {
            if !is_first(language) && is_new(language) {
                is_this(items.next(), language, text)?;
            }
        }
        need(items.next().is_none(), VALUE)
    }

    fn added_structure(
        &self,
        definition: &'static StructDef,
        new: &Structure,
        asked: &[NewField],
    ) -> Result<(), CheckFault> {
        need(
            matches!(new.form, StructureForm::ParseType)
                && !asked.is_empty()
                && new.fields.len() == asked.len(),
            VALUE,
        )?;
        new.fields
            .iter()
            .zip(asked)
            .try_for_each(|(new, asked)| self.added_field(definition, new, asked, false))
    }

    fn added_field(
        &self,
        definition: &'static StructDef,
        new: &Field,
        asked: &NewField,
        as_attribute: bool,
    ) -> Result<(), CheckFault> {
        let table = known_field(definition, |known| known == asked.name).ok_or(VALUE)?;
        let FieldValue::Set(value) = &asked.value else {
            return Err(VALUE);
        };
        need(
            is_named(self.same.new, new.name, &asked.name)
                && matches!(new.written, Written::Attribute(_)) == as_attribute,
            VALUE,
        )?;
        self.added(Form::of_field(definition, table)?, &new.value, value)
    }

    /// The fields in the order they must have: the old ones less those removed, then the new ones
    /// in the order asked for.
    fn changed_structure(
        &self,
        definition: &'static StructDef,
        (old_own, old): (ElementPlace, &Structure),
        (new_own, new): (ElementPlace, &Structure),
        asked: &[NewField],
    ) -> Result<(), CheckFault> {
        let is_right = match (old.form, new.form) {
            (StructureForm::Description(old_inner), StructureForm::Description(new_inner)) => {
                self.same_tag(old_inner, new_inner, &old.fields, &new.fields, false)
            }
            (StructureForm::ParseType, StructureForm::ParseType) => true,
            (StructureForm::Attributes, StructureForm::Attributes) => {
                self.same_tag(old_own, new_own, &old.fields, &new.fields, true)
            }
            _ => false,
        };
        need(is_right && !new.fields.is_empty(), DETAIL)?;

        // Each is given once, or one of them would go unseen.
        let given: HashSet<_> = asked.iter().map(|asked| &asked.name).collect();
        need(given.len() == asked.len(), VALUE)?;
        let mut found = new.fields.iter();
        let mut there = HashSet::new();
        for old in &old.fields {
            let table = known_field(definition, |known| is_named(self.same.old, old.name, known));
            let asked = table.map(|table| {
                there.insert(table.xmp_id);
                let asked = asked.iter().find(|asked| asked.name == table.xmp_id);
                (table, asked)
            });
            let value = match asked {
                // Known, and not to be there any more.
                Some((_, None)) => continue,
                Some((table, Some(asked))) => match &asked.value {
                    FieldValue::Set(value) => Some((table, value)),
                    FieldValue::Kept => None,
                },
                None => None,
            };
            let new = found.next().ok_or(DETAIL)?;
            need(self.same.name(old.name, new.name), DETAIL)?;
            match value {
                Some((table, value)) => {
                    self.changed(
                        Form::of_field(definition, table)?,
                        (&old.value, old.written),
                        (&new.value, new.written),
                        value,
                        false,
                    )?;
                }
                None => {
                    let bytes = match (old.written, new.written) {
                        (Written::Element(old), Written::Element(new)) => {
                            self.same.part(old.whole(), new.whole())
                        }
                        (Written::Attribute(old), Written::Attribute(new)) => {
                            self.same.part(old.whole(), new.whole())
                        }
                        _ => false,
                    };
                    // The same bytes may mean something else with another prefix around them.
                    need(bytes && self.same.value(&old.value, &new.value), DETAIL)?;
                }
            }
        }
        let as_attribute = matches!(old.form, StructureForm::Attributes);
        for asked in asked {
            if !there.contains(asked.name.as_str()) {
                let new = found.next().ok_or(VALUE)?;
                self.added_field(definition, new, asked, as_attribute)?;
            }
        }
        need(found.next().is_none(), DETAIL)
    }

    /// Whether the start tags have the same name and the same attributes, written the same way, in
    /// the same order. The structure's fields are left out, since they are looked at by themselves;
    /// with `may_declare` the new tag may have more declarations, for fields that are attributes.
    fn same_tag(
        &self,
        old: ElementPlace,
        new: ElementPlace,
        old_fields: &[Field],
        new_fields: &[Field],
        may_declare: bool,
    ) -> bool {
        let (Some(olds), Some(news)) = (
            other_attributes(self.same.old, old, old_fields),
            other_attributes(self.same.new, new, new_fields),
        ) else {
            return false;
        };
        let mut olds = olds.into_iter().peekable();
        for attribute in news {
            let is_old = olds.next_if(|old| self.same.part(old.whole(), attribute.whole()));
            let name = self.same.new.part(attribute.name()).unwrap_or_default();
            if is_old.is_none() && !(may_declare && name.starts_with("xmlns:")) {
                return false;
            }
        }
        olds.next().is_none() && self.same.part(old.name(), new.name())
    }
}

/// The attributes and declarations in the start tag that are not among the fields.
fn other_attributes(
    build: &SidecarBuild,
    element: ElementPlace,
    fields: &[Field],
) -> Option<Vec<AttributePlace>> {
    let fields: HashSet<_> = fields
        .iter()
        .filter_map(|field| match field.written {
            Written::Attribute(attribute) => Some(attribute.name().range().start),
            Written::Element(_) => None,
        })
        .collect();
    let closing = if element.content().is_some() { 1 } else { 2 };
    let end = element.start_tag().range().end.checked_sub(closing)?;
    let mut from = element.name().range().end;
    let mut others = Vec::new();
    while let Some(attribute) = next_attribute(build.text(), from, end).ok()? {
        from = attribute.value.range().end + 1;
        if !fields.contains(&attribute.name.range().start) {
            others.push(AttributePlace {
                space: attribute.space,
                name: attribute.name,
                value: attribute.value,
            });
        }
    }
    Some(others)
}

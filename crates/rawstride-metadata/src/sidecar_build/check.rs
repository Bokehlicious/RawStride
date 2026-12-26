//! The check of a changed sidecar against the old one. It is made at every change, not only in
//! tests, and uses nothing the writing worked out but the changed places. Those are checked too:
//! each must be one the old file allows for its change.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::iter::Peekable;
use std::ops::Range;

use super::change::{Action, Change, Changed, Key, key_of};
use super::check_values::{Form, Values};
use super::second_look::second_look;
use super::values::NewValue;
use super::xml::next_attribute;
use super::{
    ElementPlace, NAMESPACES, Place, Property, Refusal, SidecarBuild, Structure, StructureForm,
    Text, Value, Written,
};

/// What is wrong with a changed sidecar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckFault {
    /// The new file would be refused.
    Refused(Refusal),
    /// It is in another encoding.
    Encoding,
    /// Something outside the changed places is not as it was.
    OtherBytes,
    /// A changed place is not one that the change allows, or holds more than what was asked for.
    Place,
    /// A property that was not changed is lost, moved, added or read in another way.
    OtherProperty,
    /// A property that was set does not read as the value given, or one that was removed is there.
    Value,
    /// Something in a property that was set, such as another language or a field that RawStride does
    /// not know, is not as it was.
    Detail,
    /// All of that is right as it was read the first time, but not in the second reading
    /// (`second_look`).
    SecondReading,
}

impl fmt::Display for CheckFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(refusal) => refusal.fmt(f),
            Self::Encoding => f.write_str("it is in another encoding"),
            Self::OtherBytes => f.write_str("something else in it was changed"),
            Self::Place => f.write_str("a place was changed that should not be"),
            Self::OtherProperty => f.write_str("another property was changed"),
            Self::Value => f.write_str("a value is not the one that was to be saved"),
            Self::Detail => f.write_str("a detail that was to stay was changed"),
            Self::SecondReading => f.write_str("a second reading of it found something else"),
        }
    }
}

/// Checks `bytes`, the new file, against the old one, the changes asked for and the places changed,
/// which are in the order of the text.
pub(super) fn check(
    old: &SidecarBuild,
    changes: &[Change<'_>],
    changed: &[Changed],
    bytes: &[u8],
) -> Result<(), CheckFault> {
    let new = &SidecarBuild::read(bytes).map_err(CheckFault::Refused)?;
    if new.encoding() != old.encoding() {
        return Err(CheckFault::Encoding);
    }
    check_between(old.text(), new.text(), changed)?;

    let mut asked = HashMap::new();
    let mut forms = HashMap::new();
    for change in changes {
        let key = key_of(change.property).map_err(|_| CheckFault::Value)?;
        let action = match change.action {
            // The same as a single text, and as strictly checked.
            Action::SetValue(NewValue::Text(text)) => Action::Set(text),
            action => action,
        };
        let form = Form::of_property(change.property)?;
        if matches!(action, Action::Set(_)) && !matches!(form, Form::Text) {
            return Err(CheckFault::Value);
        }
        if asked.insert(key, action).is_some() {
            return Err(CheckFault::Value);
        }
        forms.insert(key, form);
    }
    let before = Asked::find(old, &asked);
    let after = Asked::find(new, &asked);
    let same = Same::new(old, new);
    check_values(&same, &asked, &forms, &before, &after)?;
    check_others(&same, &asked, &before, &after)?;
    check_changed(old, new, &asked, &forms, &before, &after, changed)?;
    second_look(old.text(), bytes, changes)
}

/// Every part of the old text between the changed places stands in the new one, in order.
fn check_between(old: &str, new: &str, changed: &[Changed]) -> Result<(), CheckFault> {
    let mut old_end = 0;
    let mut new_end = 0;
    let same = |old: Option<&str>, new: Option<&str>| {
        if old.is_some() && old == new {
            Ok(())
        } else {
            Err(CheckFault::OtherBytes)
        }
    };
    for place in changed {
        let (old_place, new_place) = (place.old.range(), place.new.range());
        same(
            old.get(old_end..old_place.start),
            new.get(new_end..new_place.start),
        )?;
        if old.get(old_place.clone()).is_none() || new.get(new_place.clone()).is_none() {
            return Err(CheckFault::OtherBytes);
        }
        old_end = old_place.end;
        new_end = new_place.end;
    }
    same(old.get(old_end..), new.get(new_end..))
}

/// The properties of one file that a change is asked for.
struct Asked<'b> {
    found: HashMap<Key<'b>, &'b Property>,
    /// Their numbers in the file.
    numbers: HashMap<usize, Key<'b>>,
}

impl<'b> Asked<'b> {
    fn find(build: &'b SidecarBuild, asked: &HashMap<Key<'b>, Action<'b>>) -> Self {
        let mut result = Self {
            found: HashMap::new(),
            numbers: HashMap::new(),
        };
        for (number, property) in build.properties().iter().enumerate() {
            // By the address itself, not by which addresses the writing found in the file.
            let address = build.address_number(property.name.address);
            let Some((_, address)) = NAMESPACES.iter().find(|(_, known)| *known == address) else {
                continue;
            };
            if let Some((key, _)) =
                asked.get_key_value(&(*address, build.local_name(property.name)))
            {
                result.found.insert(*key, property);
                result.numbers.insert(number, *key);
            }
        }
        result
    }
}

fn check_values(
    same: &Same<'_>,
    asked: &HashMap<Key<'_>, Action<'_>>,
    forms: &HashMap<Key<'_>, Form>,
    before: &Asked<'_>,
    after: &Asked<'_>,
) -> Result<(), CheckFault> {
    let new = same.new;
    let values = Values::new(same);
    for (key, action) in asked {
        let is_so = match (action, after.found.get(key)) {
            (Action::SetValue(asked), Some(property)) => {
                let form = *forms.get(key).ok_or(CheckFault::Value)?;
                let value = property.value.as_ref().map_err(|_| CheckFault::Value)?;
                match before.found.get(key) {
                    None => values.added(form, value, asked)?,
                    Some(old) => {
                        let old_value = old.value.as_ref().map_err(|_| CheckFault::Value)?;
                        values.changed(
                            form,
                            (old_value, old.written),
                            (value, property.written),
                            asked,
                            true,
                        )?;
                    }
                }
                true
            }
            (Action::Remove, found) => found.is_none(),
            (Action::Set(text), Some(property)) => {
                text_of(property).is_some_and(|found| new.value(found).as_deref() == Some(*text))
            }
            (Action::Set(_) | Action::SetValue(_), None) => false,
        };
        if !is_so {
            return Err(CheckFault::Value);
        }
    }
    Ok(())
}

fn text_of(property: &Property) -> Option<Text> {
    match property.value {
        Ok(Value::Text(text)) => Some(text),
        _ => None,
    }
}

/// Every property that is neither added nor removed is where it was among the others, and those
/// that were not set are the same in everything.
fn check_others(
    same: &Same<'_>,
    asked: &HashMap<Key<'_>, Action<'_>>,
    before: &Asked<'_>,
    after: &Asked<'_>,
) -> Result<(), CheckFault> {
    let (old, new) = (same.old, same.new);
    let added = asked.keys().any(|key| is_added(key, before, after));
    let descriptions = match old.descriptions().len() {
        0 => usize::from(added),
        count => count,
    };
    if new.descriptions().len() != descriptions {
        return Err(CheckFault::OtherProperty);
    }

    let mut left = old
        .properties()
        .iter()
        .enumerate()
        .filter(|(number, _)| {
            let key = before.numbers.get(number);
            key.and_then(|key| asked.get(key)) != Some(&Action::Remove)
        })
        .map(|(number, property)| (property, before.numbers.contains_key(&number)));
    let kept = new
        .properties()
        .iter()
        .enumerate()
        .filter(|(number, _)| {
            let key = after.numbers.get(number);
            !key.is_some_and(|key| is_added(key, before, after))
        })
        .map(|(_, property)| property);
    for new_property in kept {
        let (old_property, is_set) = left.next().ok_or(CheckFault::OtherProperty)?;
        if !same.property(old_property, new_property, is_set) {
            return Err(CheckFault::OtherProperty);
        }
    }
    match left.next() {
        Some(_) => Err(CheckFault::OtherProperty),
        None => Ok(()),
    }
}

fn is_added(key: &Key<'_>, before: &Asked<'_>, after: &Asked<'_>) -> bool {
    after.found.contains_key(key) && !before.found.contains_key(key)
}

/// Compares what stands in the two files. The places in them differ.
pub(super) struct Same<'a> {
    pub old: &'a SidecarBuild,
    pub new: &'a SidecarBuild,
    /// The new file's number for each of the old file's addresses, so that a long address is not
    /// compared once per name.
    addresses: Vec<Option<u32>>,
}

impl<'a> Same<'a> {
    fn new(old: &'a SidecarBuild, new: &'a SidecarBuild) -> Self {
        let numbers: HashMap<&str, u32> =
            new.addresses.iter().map(String::as_str).zip(0..).collect();
        let addresses = old
            .addresses
            .iter()
            .map(|address| numbers.get(address.as_str()).copied())
            .collect();
        Self {
            old,
            new,
            addresses,
        }
    }

    pub fn name(&self, old: super::Name, new: super::Name) -> bool {
        self.addresses.get(old.address as usize) == Some(&Some(new.address))
            && self.part(old.local, new.local)
    }

    pub fn part(&self, old: Place, new: Place) -> bool {
        let old = self.old.part(old);
        old.is_some() && old == self.new.part(new)
    }

    fn property(&self, old: &Property, new: &Property, is_set: bool) -> bool {
        let written = match (old.written, new.written) {
            (Written::Attribute(old), Written::Attribute(new)) => {
                self.part(old.name(), new.name())
                    && (is_set || self.part(old.with_space(), new.with_space()))
            }
            (Written::Element(old), Written::Element(new)) => {
                self.part(old.name(), new.name()) && (is_set || self.part(old.whole(), new.whole()))
            }
            (Written::Attribute(_), Written::Element(_))
            | (Written::Element(_), Written::Attribute(_)) => false,
        };
        let value = is_set
            || match (&old.value, &new.value) {
                (Ok(old), Ok(new)) => self.value(old, new),
                (Err(old), Err(new)) => old == new,
                (Ok(_), Err(_)) | (Err(_), Ok(_)) => false,
            };
        written && value && old.description == new.description && self.name(old.name, new.name)
    }

    fn text(&self, old: Text, new: Text) -> bool {
        let value = self.old.value(old);
        old.is_attribute() == new.is_attribute()
            && old.place().is_some() == new.place().is_some()
            && value.is_some()
            && value == self.new.value(new)
    }

    pub fn value(&self, old: &Value, new: &Value) -> bool {
        match (old, new) {
            (Value::Text(old), Value::Text(new)) => self.text(*old, *new),
            (Value::List(old), Value::List(new)) => {
                old.kind == new.kind
                    && old.items.len() == new.items.len()
                    && old.items.iter().zip(&new.items).all(|(old, new)| {
                        old.language.is_some() == new.language.is_some()
                            && self.old.language(old) == self.new.language(new)
                            && self.value(&old.value, &new.value)
                    })
            }
            (Value::Structure(old), Value::Structure(new)) => self.structure(old, new),
            _ => false,
        }
    }

    fn structure(&self, old: &Structure, new: &Structure) -> bool {
        let form = matches!(
            (old.form, new.form),
            (StructureForm::Description(_), StructureForm::Description(_))
                | (StructureForm::ParseType, StructureForm::ParseType)
                | (StructureForm::Attributes, StructureForm::Attributes)
        );
        form && old.fields.len() == new.fields.len()
            && old.fields.iter().zip(&new.fields).all(|(old, new)| {
                self.name(old.name, new.name) && self.value(&old.value, &new.value)
            })
    }
}

/// Every changed place is one that the old file allows for a change, no two are for the same
/// change, and each holds exactly what the change asks for.
fn check_changed(
    old: &SidecarBuild,
    new: &SidecarBuild,
    asked: &HashMap<Key<'_>, Action<'_>>,
    forms: &HashMap<Key<'_>, Form>,
    before: &Asked<'_>,
    after: &Asked<'_>,
    changed: &[Changed],
) -> Result<(), CheckFault> {
    // Where the values that are set stand, and what is removed by where it begins.
    let mut values = HashMap::new();
    let mut removed = BTreeMap::new();
    // The elements that something may be changed in, by where they begin.
    let mut open = BTreeMap::new();
    for (key, property) in &before.found {
        match asked.get(key) {
            Some(Action::Set(_)) => {
                let text = text_of(property).ok_or(CheckFault::OtherProperty)?;
                let place = match (text.place(), property.written) {
                    (Some(place), _) => place.range(),
                    (None, Written::Element(element)) => closing(element),
                    (None, Written::Attribute(_)) => return Err(CheckFault::Place),
                };
                let new = after.found.get(key).ok_or(CheckFault::Value)?;
                values.insert(place, (text.place().is_none(), *new));
            }
            Some(Action::SetValue(_)) => {
                let new = after.found.get(key).ok_or(CheckFault::Value)?;
                let (Written::Element(old), Written::Element(new)) =
                    (property.written, new.written)
                else {
                    return Err(CheckFault::Place);
                };
                let new = new.whole().range();
                open.insert(old.whole().range().start, (old.whole().range(), new));
            }
            Some(Action::Remove) => {
                // What the table has as one text is not removed when it is something else.
                match forms.get(key) {
                    Some(Form::Text) | None => text_of(property).is_some(),
                    Some(_) => property.value.is_ok(),
                }
                .then_some(())
                .ok_or(CheckFault::OtherProperty)?;
                let place = match property.written {
                    Written::Attribute(attribute) => attribute.with_space(),
                    Written::Element(element) => element.whole(),
                };
                removed.insert(place.range().start, property.written);
            }
            None => return Err(CheckFault::Place),
        }
    }
    let mut added: Vec<Range<usize>> = Vec::new();
    let mut seen = HashSet::new();
    for (key, property) in &after.found {
        if is_added(key, before, after) {
            match property.written {
                Written::Element(element) if seen.insert(element.whole().range().start) => {
                    added.push(element.whole().range());
                }
                _ => return Err(CheckFault::Place),
            }
        }
    }
    added.sort_by_key(|whole| whole.start);
    let mut added = added.into_iter().peekable();

    for place in changed {
        let old_place = place.old.range();
        let is_right = if let Some((opened, property)) = values.remove(&old_place) {
            is_value(new, property, opened, place.new)
        } else if open
            .range(..=old_place.start)
            .next_back()
            .is_some_and(|(_, (old, new))| is_in(old, new, place))
        {
            true
        } else if let Some((_, written)) = removed.range(old_place.start..).next()
            && !place.old.is_empty()
            && place.new.is_empty()
        {
            let start = match written {
                Written::Attribute(attribute) => attribute.with_space().range().start,
                Written::Element(element) => element.whole().range().start,
            };
            let is_right = is_removal(old.text(), *written, old_place);
            removed.remove(&start);
            is_right
        } else {
            is_addition(old, new, place, &mut added)
        };
        if !is_right {
            return Err(CheckFault::Place);
        }
    }
    if added.next().is_some() || !removed.is_empty() {
        return Err(CheckFault::Place);
    }
    Ok(())
}

/// Whether the place is in the old element and in the new one, after the beginning of both and
/// before their end, or up to the end of both when a `/>` is opened.
fn is_in(old: &Range<usize>, new: &Range<usize>, place: &Changed) -> bool {
    let (old_place, new_place) = (place.old.range(), place.new.range());
    let begins = old.start < old_place.start && new.start < new_place.start;
    let ends = (old_place.end < old.end && new_place.end < new.end)
        || (!place.old.is_empty() && old_place.end == old.end && new_place.end == new.end);
    begins && ends
}

/// The `/>` of an element that closes itself.
fn closing(element: ElementPlace) -> Range<usize> {
    let end = element.start_tag().range().end;
    end.saturating_sub(2)..end
}

/// Whether the new place is the property's text, or with `opened` that text and its tags' ends.
fn is_value(new: &SidecarBuild, property: &Property, opened: bool, place: Place) -> bool {
    if !opened {
        return text_of(property).and_then(Text::place) == Some(place);
    }
    match property.written {
        Written::Element(element) => {
            element.content().is_some() && is_opened(new, element, place.range())
        }
        Written::Attribute(_) => false,
    }
}

/// Whether the place goes from the `>` of the element's start tag to its end, and the end tag is
/// plain.
fn is_opened(new: &SidecarBuild, element: ElementPlace, place: Range<usize>) -> bool {
    let name = new.part(element.name()).unwrap_or_default();
    let end_tag = element.end_tag().and_then(|end_tag| new.part(end_tag));
    place.start + 1 == element.start_tag().range().end
        && place.end == element.whole().range().end
        && end_tag
            .and_then(|end_tag| end_tag.strip_prefix("</"))
            .and_then(|end_tag| end_tag.strip_suffix('>'))
            == Some(name)
}

/// Whether the place is an attribute with the white space before it, an element, or the lines that
/// an element has for itself with one line end.
fn is_removal(old: &str, written: Written, place: Range<usize>) -> bool {
    let whole = match written {
        Written::Attribute(attribute) => return place == attribute.with_space().range(),
        Written::Element(element) => element.whole().range(),
    };
    if place == whole {
        return true;
    }
    let (Some(line), Some(before), Some(after), Some(rest)) = (
        old.get(..place.start),
        old.get(place.start..whole.start),
        old.get(whole.end..place.end),
        old.get(place.end..),
    ) else {
        return false;
    };
    let is_blank = |text: &str| text.bytes().all(|byte| matches!(byte, b' ' | b'\t'));
    let blanks = after
        .strip_suffix("\r\n")
        .or_else(|| after.strip_suffix('\n'))
        // Not half a line end.
        .or_else(|| after.strip_suffix('\r').filter(|_| !rest.starts_with('\n')));
    line.ends_with(['\r', '\n']) && is_blank(before) && blanks.is_some_and(is_blank)
}

/// Whether the place is one where properties can be added, and holds nothing but the next of those
/// that were added, and white space.
fn is_addition(
    old: &SidecarBuild,
    new: &SidecarBuild,
    place: &Changed,
    added: &mut Peekable<impl Iterator<Item = Range<usize>>>,
) -> bool {
    if old.descriptions().is_empty() {
        let ([description], Some(inner)) = (
            new.descriptions(),
            inner_place(old.rdf(), new, new.rdf(), place),
        ) else {
            return false;
        };
        let whole = description.whole().range();
        let Some(content) = description.content() else {
            return false;
        };
        return is_new_description(new, *description)
            && is_space(new, inner.start..whole.start)
            && is_space(new, whole.end..inner.end)
            && holds_only(new, content.range(), added);
    }
    let position = place.old.range().start;
    let number = old
        .descriptions()
        .partition_point(|description| description.whole().range().start <= position)
        .checked_sub(1);
    let Some((old, element)) = number.and_then(|number| {
        Some((
            old.descriptions().get(number)?,
            new.descriptions().get(number)?,
        ))
    }) else {
        return false;
    };
    inner_place(*old, new, *element, place).is_some_and(|inner| holds_only(new, inner, added))
}

/// What was added in the element: the new place itself, when the old one is an empty place in its
/// content, or the content, when the old one is the `/>` that was opened.
fn inner_place(
    old: ElementPlace,
    build: &SidecarBuild,
    new: ElementPlace,
    place: &Changed,
) -> Option<Range<usize>> {
    let old_place = place.old.range();
    let new_content = new.content()?.range();
    match old.content() {
        Some(content) => {
            let content = content.range();
            let new_place = place.new.range();
            (place.old.is_empty()
                && content.start <= old_place.start
                && old_place.end <= content.end
                && new_content.start <= new_place.start
                && new_place.end <= new_content.end)
                .then_some(new_place)
        }
        None => (old_place == closing(old) && is_opened(build, new, place.new.range()))
            .then_some(new_content),
    }
}

/// Whether the start tag has an empty `rdf:about` and else only declarations.
fn is_new_description(new: &SidecarBuild, description: ElementPlace) -> bool {
    let name = new.part(description.name()).unwrap_or_default();
    let Some((prefix, _)) = name.split_once(':') else {
        return false;
    };
    let about = format!("{prefix}:about");
    let end = description.start_tag().range().end.saturating_sub(1);
    let mut from = description.name().range().end;
    let mut has_about = false;
    while let Ok(Some(attribute)) = next_attribute(new.text(), from, end) {
        from = attribute.value.range().end + 1;
        match new.part(attribute.name) {
            Some(name) if name == about && attribute.value.is_empty() => has_about = true,
            Some(name) if name.starts_with("xmlns:") => {}
            _ => return false,
        }
    }
    has_about
}

/// Whether the place holds one or more of the added properties, the next in order, and between
/// them only white space.
fn holds_only(
    new: &SidecarBuild,
    place: Range<usize>,
    added: &mut Peekable<impl Iterator<Item = Range<usize>>>,
) -> bool {
    let mut end = place.start;
    while let Some(whole) = added.next_if(|whole| whole.end <= place.end) {
        if !is_space(new, end..whole.start) {
            return false;
        }
        end = whole.end;
    }
    end > place.start && is_space(new, end..place.end)
}

fn is_space(new: &SidecarBuild, place: Range<usize>) -> bool {
    new.text().get(place).is_some_and(|text| {
        text.bytes()
            .all(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
    })
}

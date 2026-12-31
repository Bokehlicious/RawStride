//! The texts of what a save kept, left or did in another way (ADR 0032 H2, T730, task rule 13).
//! What is due to be told is decided by [`WriteNote::to_tell`](rawstride_metadata::WriteNote).

use rawstride_metadata::{Detail, EntryName, HowToRemove, ToTell, WhyLeft};

use crate::{Language, property_label};

/// The most characters of an entry's texts, and of one detail's.
const MAX_TEXT: usize = 80;
/// The most details named in one line.
const MAX_DETAILS: usize = 8;
/// The most characters of the reason why RawStride's own copy was not accepted.
const MAX_REASON: usize = 300;

/// The lines about one or more writes, those of what was not saved apart.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NoteLines {
    pub unsaved: Vec<String>,
    /// What was kept, what was removed, and that ExifTool wrote the file.
    pub other: Vec<String>,
}

impl NoteLines {
    /// The lines of one write, each with the image's name, or without it where only one image is
    /// shown.
    pub fn of(file: Option<&str>, tell: &[ToTell]) -> Self {
        let mut lines = Self::default();
        for told in tell {
            let line = match file {
                Some(file) => save_note_of_text(file, told),
                None => save_note_text(told),
            };
            if told.is_unsaved() {
                lines.unsaved.push(line);
            } else {
                lines.other.push(line);
            }
        }
        lines
    }

    pub fn is_empty(&self) -> bool {
        self.unsaved.is_empty() && self.other.is_empty()
    }

    pub fn append(&mut self, mut more: Self) {
        self.unsaved.append(&mut more.unsaved);
        self.other.append(&mut more.other);
    }

    /// For where only the last line is shown, or the first ones are dropped: what was not saved
    /// comes last.
    pub fn into_unsaved_last(self) -> impl Iterator<Item = String> {
        self.other.into_iter().chain(self.unsaved)
    }
}

/// The line about the image `file`.
fn save_note_of_text(file: &str, told: &ToTell) -> String {
    format!("{file}: {}", save_note_text(told))
}

/// The line without the image's name.
fn save_note_text(told: &ToTell) -> String {
    match told {
        ToTell::ListLeft {
            list,
            why,
            is_rest_saved,
            is_position_left,
        } => {
            let line = list_left_text(&entry_text(list), why);
            let rest = if *is_rest_saved && matches!(why, WhyLeft::WouldBeLost(_)) {
                " The other changes were saved."
            } else {
                ""
            };
            let position = if *is_position_left {
                " The position was not saved either."
            } else {
                ""
            };
            format!("{line}{rest}{position}")
        }
        ToTell::PositionLeft { why } => position_left_text(why),
        ToTell::PositionRemoved { entry } => format!(
            "{}: the position in it was removed, because the places were changed.",
            entry_text(entry)
        ),
        ToTell::Kept {
            entry,
            details,
            remove,
        } => {
            let remove = match remove {
                Some(HowToRemove::RemoveEntry) => " To remove it, remove the whole entry.",
                Some(HowToRemove::EmptyFields) => " To remove it, empty all its fields and save.",
                None => "",
            };
            format!(
                "{} kept {}, which RawStride does not know.{remove}",
                entry_text(entry),
                details_text(details)
            )
        }
        ToTell::KeptUnreadable { entry, details } => format!(
            "{} kept {}, which RawStride cannot read.",
            entry_text(entry),
            details_text(details)
        ),
        ToTell::ByExifTool { reason } => format!(
            "saved by ExifTool, because RawStride's own copy was not accepted ({}).",
            short_text(reason, MAX_REASON)
        ),
    }
}

fn list_left_text(list: &str, why: &WhyLeft) -> String {
    match why {
        WhyLeft::WouldBeLost(details) => format!(
            "{list} was not saved, because {} would have been lost.",
            details_text(details)
        ),
        WhyLeft::NoPair => format!(
            "{list} was not saved, because the old entries hold details RawStride does not know. \
             Remove the old entries first, then make the change again."
        ),
        WhyLeft::Changed => format!(
            "{list} was not saved, because another program has changed it since it was read. \
             Open the image again and make the change anew."
        ),
        WhyLeft::Unreadable => {
            format!("{list} was not saved, because RawStride cannot read all of it.")
        }
    }
}

fn position_left_text(why: &WhyLeft) -> String {
    let places = property_label("Iptc4xmpExt:LocationCreated", Language::En);
    match why {
        WhyLeft::WouldBeLost(details) => format!(
            "The position was not saved, because {} in {places} would have been lost.",
            details_text(details)
        ),
        WhyLeft::NoPair => format!(
            "The position was not saved, because the old entries in {places} hold details \
             RawStride does not know. Remove the old entries first, then make the change again."
        ),
        WhyLeft::Changed => format!(
            "The position was not saved, because another program has changed {places} since it was \
             read. Open the image again and make the change anew."
        ),
        WhyLeft::Unreadable => {
            format!("The position was not saved, because RawStride cannot read all of {places}.")
        }
    }
}

/// The last line of a run that left the position on more than one image. `without` is every image
/// that did not get it.
pub fn no_position_count_text(without: usize, total: usize) -> String {
    format!("{without} of {total} images did not get their position.")
}

/// The last line of a run that left something on more than one image. `incomplete` is every image
/// that was not saved as asked for.
pub fn not_complete_count_text(incomplete: usize, total: usize) -> String {
    format!("{incomplete} of {total} images were not saved completely.")
}

/// "Location Created (Umeå)", "Person Shown in the Image (Anna), Characteristics".
fn entry_text(entry: &EntryName) -> String {
    let property = property_label(entry.property, Language::En);
    let texts = short_text(&entry.texts.join(", "), MAX_TEXT);
    let entry_name = if texts.is_empty() {
        property
    } else {
        format!("{property} ({texts})")
    };
    match entry.field {
        Some(field) => format!("{entry_name}, {}", property_label(field, Language::En)),
        None => entry_name,
    }
}

/// `"Venue: Umeå stadshus", "Seat: 7"`.
fn details_text(details: &[Detail]) -> String {
    let detail = |detail: &Detail| {
        let name = match detail.known {
            Some(id) => property_label(id, Language::En),
            None => detail.name.clone(),
        };
        let name = short_text(&name, MAX_TEXT);
        let text = short_text(&detail.text, MAX_TEXT);
        match (name.is_empty(), text.is_empty()) {
            (false, false) => format!("\"{name}: {text}\""),
            (false, true) => format!("\"{name}\""),
            (true, _) => format!("\"{text}\""),
        }
    };
    let mut texts: Vec<_> = details.iter().take(MAX_DETAILS).map(detail).collect();
    if details.len() > MAX_DETAILS {
        texts.push("…".to_owned());
    }
    texts.join(", ")
}

/// On one line, at most `max` characters, the last then `…`.
fn short_text(text: &str, max: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= max {
        return line;
    }
    let cut: String = line.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", cut.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CREATED: &str = "Iptc4xmpExt:LocationCreated";
    const ARTWORKS: &str = "Iptc4xmpExt:ArtworkOrObject";
    const PERSONS: &str = "Iptc4xmpExt:PersonInImageWDetails";
    const TRAITS: &str = "Iptc4xmpExt:PersonCharacteristic";
    const CONTACT: &str = "Iptc4xmpCore:CreatorContactInfo";

    fn entry(property: &'static str, texts: &[&str]) -> EntryName {
        EntryName {
            property,
            texts: texts.iter().map(|text| (*text).to_owned()).collect(),
            field: None,
        }
    }

    fn detail(name: &str, text: &str) -> Detail {
        Detail {
            name: name.to_owned(),
            text: text.to_owned(),
            known: None,
            is_empty: text.is_empty(),
        }
    }

    fn venue() -> Vec<Detail> {
        vec![detail("Venue", "Umeå stadshus")]
    }

    fn text_of(told: &ToTell) -> String {
        let lines = NoteLines::of(None, std::slice::from_ref(told));
        let all: Vec<_> = lines.into_unsaved_last().collect();
        assert_eq!(all.len(), 1);
        all[0].clone()
    }

    fn left(why: WhyLeft, is_rest_saved: bool, is_position_left: bool) -> String {
        text_of(&ToTell::ListLeft {
            list: entry(CREATED, &[]),
            why,
            is_rest_saved,
            is_position_left,
        })
    }

    fn kept(entry: EntryName, details: Vec<Detail>, remove: Option<HowToRemove>) -> String {
        text_of(&ToTell::Kept {
            entry,
            details,
            remove,
        })
    }

    #[test]
    fn what_was_kept() {
        let remove = Some(HowToRemove::RemoveEntry);
        assert_eq!(
            kept(entry(CREATED, &["Umeå"]), venue(), remove),
            "Location Created (Umeå) kept \"Venue: Umeå stadshus\", which RawStride does not know. \
             To remove it, remove the whole entry."
        );
        assert_eq!(
            kept(entry(CREATED, &[]), venue(), None),
            "Location Created kept \"Venue: Umeå stadshus\", which RawStride does not know."
        );
        let contact = format!(
            "{} (Umeå) kept \"Venue: Umeå stadshus\", which RawStride does not know. To remove it, \
             empty all its fields and save.",
            property_label(CONTACT, Language::En)
        );
        let remove = Some(HowToRemove::EmptyFields);
        assert_eq!(kept(entry(CONTACT, &["Umeå"]), venue(), remove), contact);
        let date = Detail {
            known: Some("Iptc4xmpExt:AODateCreated"),
            ..detail("AODateCreated", "abc")
        };
        assert_eq!(
            text_of(&ToTell::KeptUnreadable {
                entry: entry(ARTWORKS, &["Anna"]),
                details: vec![date],
            }),
            "Artwork or Object in the Image (Anna) kept \"Date Created: abc\", which RawStride \
             cannot read."
        );
    }

    #[test]
    fn a_list_that_was_left_by_reason() {
        let lost = "Location Created was not saved, because \"Venue: Umeå stadshus\" would have \
                    been lost.";
        let rest = "The other changes were saved.";
        let position = "The position was not saved either.";
        let why = || WhyLeft::WouldBeLost(venue());
        assert_eq!(left(why(), false, false), lost);
        assert_eq!(left(why(), true, false), format!("{lost} {rest}"));
        assert_eq!(left(why(), false, true), format!("{lost} {position}"));
        for (why, text) in [
            (
                WhyLeft::NoPair,
                "Location Created was not saved, because the old entries hold details RawStride \
                 does not know. Remove the old entries first, then make the change again.",
            ),
            (
                WhyLeft::Changed,
                "Location Created was not saved, because another program has changed it since it \
                 was read. Open the image again and make the change anew.",
            ),
            (
                WhyLeft::Unreadable,
                "Location Created was not saved, because RawStride cannot read all of it.",
            ),
        ] {
            assert_eq!(left(why.clone(), false, false), text);
            assert_eq!(left(why.clone(), true, false), text);
            assert_eq!(left(why, false, true), format!("{text} {position}"));
        }
    }

    #[test]
    fn a_position_that_was_left_by_reason() {
        for (why, text) in [
            (
                WhyLeft::WouldBeLost(venue()),
                "The position was not saved, because \"Venue: Umeå stadshus\" in Location Created \
                 would have been lost.",
            ),
            (
                WhyLeft::NoPair,
                "The position was not saved, because the old entries in Location Created hold \
                 details RawStride does not know. Remove the old entries first, then make the \
                 change again.",
            ),
            (
                WhyLeft::Changed,
                "The position was not saved, because another program has changed Location Created \
                 since it was read. Open the image again and make the change anew.",
            ),
            (
                WhyLeft::Unreadable,
                "The position was not saved, because RawStride cannot read all of Location \
                 Created.",
            ),
        ] {
            assert_eq!(text_of(&ToTell::PositionLeft { why }), text);
        }
    }

    #[test]
    fn a_position_removed_exiftools_write_and_the_numbers() {
        assert_eq!(
            text_of(&ToTell::PositionRemoved {
                entry: entry(CREATED, &["Lund"]),
            }),
            "Location Created (Lund): the position in it was removed, because the places were \
             changed."
        );
        let by_exiftool = |reason: &str| {
            text_of(&ToTell::ByExifTool {
                reason: reason.to_owned(),
            })
        };
        assert_eq!(
            by_exiftool("dc:title differs"),
            "saved by ExifTool, because RawStride's own copy was not accepted (dc:title differs)."
        );
        assert!(by_exiftool(&"x".repeat(5000)).chars().count() < 400);
        assert_eq!(
            no_position_count_text(12, 300),
            "12 of 300 images did not get their position."
        );
        assert_eq!(
            not_complete_count_text(2, 3),
            "2 of 3 images were not saved completely."
        );
    }

    #[test]
    fn names_details_and_long_texts() {
        let inside = EntryName {
            field: Some(TRAITS),
            ..entry(PERSONS, &["Anna"])
        };
        let person = property_label(PERSONS, Language::En);
        let traits = property_label(TRAITS, Language::En);
        assert_eq!(entry_text(&inside), format!("{person} (Anna), {traits}"));
        assert_eq!(
            entry_text(&entry(CREATED, &["Umeå", "Sweden"])),
            "Location Created (Umeå, Sweden)"
        );
        let two = [detail("Venue", " Umeå\r\nstadshus\t1 "), detail("Seat", "")];
        assert_eq!(details_text(&two), "\"Venue: Umeå stadshus 1\", \"Seat\"");
        assert_eq!(details_text(&[detail("", "a text")]), "\"a text\"");
        // At the limit nothing is cut; one more and it is, at a character and not inside one.
        let limit = "å".repeat(MAX_TEXT);
        assert_eq!(short_text(&limit, MAX_TEXT), limit);
        let cut = format!("{}…", "å".repeat(MAX_TEXT - 1));
        assert_eq!(short_text(&format!("{limit}å"), MAX_TEXT), cut);
        let long = entry(CREATED, &[&format!("{limit}å")]);
        assert_eq!(entry_text(&long), format!("Location Created ({cut})"));
        assert_eq!(
            details_text(&[detail("Venue", &format!("{limit}å"))]),
            format!("\"Venue: {cut}\"")
        );
        let many = vec![detail("A", "1"); MAX_DETAILS + 1];
        let expected = "\"A: 1\", ".repeat(MAX_DETAILS);
        assert_eq!(details_text(&many), format!("{expected}…"));
        assert_eq!(details_text(&many[1..]), expected.trim_end_matches(", "));
    }

    #[test]
    fn the_images_name_stands_first_and_what_was_not_saved_apart() {
        let kept = ToTell::Kept {
            entry: entry(CREATED, &["Umeå"]),
            details: venue(),
            remove: None,
        };
        let left = ToTell::PositionLeft {
            why: WhyLeft::Unreadable,
        };
        let told = [left, kept];
        let mut lines = NoteLines::of(Some("IMG_1.ARW"), &told);
        assert_eq!(
            lines.unsaved,
            [
                "IMG_1.ARW: The position was not saved, because RawStride cannot read all of Location \
              Created."
            ]
        );
        assert_eq!(
            lines.other,
            [
                "IMG_1.ARW: Location Created (Umeå) kept \"Venue: Umeå stadshus\", which RawStride \
              does not know."
            ]
        );
        lines.append(NoteLines::of(Some("IMG_2.ARW"), &told));
        let all: Vec<_> = lines.into_unsaved_last().collect();
        let starts = [
            "IMG_1.ARW: L",
            "IMG_2.ARW: L",
            "IMG_1.ARW: T",
            "IMG_2.ARW: T",
        ];
        assert_eq!(all.len(), 4);
        assert!(
            all.iter()
                .zip(starts)
                .all(|(line, start)| line.starts_with(start))
        );
        assert!(NoteLines::of(None, &[]).is_empty());
        assert!(!NoteLines::of(None, &told[..1]).is_empty());
        assert!(!NoteLines::of(None, &told[1..]).is_empty());
    }
}

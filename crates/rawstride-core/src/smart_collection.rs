//! Smart collection rules (ADR 0030 §5.10).

use crate::{
    filter::Row,
    rating_filter::{LabelFilter, StarCondition, StarFilter},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Match {
    All,
    Any,
    None,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Rule {
    Row(Row),
    Rating(StarFilter, StarCondition),
    Label(LabelFilter),
    /// Includes descendants. An empty folder means the entire volume.
    Folder {
        volume_key: String,
        folder: String,
    },
    /// All search words together form one rule.
    AnyText(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleError {
    NoRules,
    AllStars,
    NoLabelChoice,
    EmptyText,
}

/// A nonempty set of active rules, kept in the order supplied.
#[derive(Clone, Debug, PartialEq)]
pub struct RuleSet {
    mode: Match,
    rules: Vec<Rule>,
}

// Row::new rejects NaN in every numeric bound, so equality is reflexive.
impl Eq for RuleSet {}

impl RuleSet {
    pub fn new(mode: Match, rules: Vec<Rule>) -> Result<Self, RuleError> {
        if rules.is_empty() {
            return Err(RuleError::NoRules);
        }
        for rule in &rules {
            match rule {
                Rule::Rating(StarFilter::All, _) => return Err(RuleError::AllStars),
                Rule::Label(labels) if labels.is_all() => return Err(RuleError::NoLabelChoice),
                Rule::AnyText(text) if text.trim().is_empty() => return Err(RuleError::EmptyText),
                _ => {}
            }
        }
        Ok(Self { mode, rules })
    }

    pub fn mode(&self) -> Match {
        self.mode
    }

    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rating_filter::{LABEL_CHOICES, LabelChoice};

    #[test]
    fn refuses_empty_sets_and_inactive_rules_even_among_active_rules() {
        let mut all = LabelFilter::default();
        for choice in LABEL_CHOICES {
            all.toggle(choice);
        }
        for mode in [Match::All, Match::Any, Match::None] {
            assert_eq!(RuleSet::new(mode, vec![]), Err(RuleError::NoRules));
            for (rule, error) in [
                (
                    Rule::Rating(StarFilter::All, StarCondition::Exactly),
                    RuleError::AllStars,
                ),
                (
                    Rule::Label(LabelFilter::default()),
                    RuleError::NoLabelChoice,
                ),
                (Rule::Label(all), RuleError::NoLabelChoice),
                (Rule::AnyText(String::new()), RuleError::EmptyText),
                (Rule::AnyText(" \t\n ".into()), RuleError::EmptyText),
            ] {
                assert_eq!(RuleSet::new(mode, vec![rule.clone()]), Err(error));
                assert_eq!(
                    RuleSet::new(mode, vec![Rule::AnyText("oak".into()), rule]),
                    Err(error)
                );
            }
        }
    }

    #[test]
    fn preserves_mode_order_spelling_and_choices() {
        let rules = vec![
            Rule::AnyText("  Oak  Hill ".into()),
            Rule::Rating(StarFilter::Stars(3), StarCondition::AtMost),
            Rule::Label(LabelFilter::only(LabelChoice::NoLabel)),
            Rule::Folder {
                volume_key: "Disk".into(),
                folder: String::new(),
            },
        ];
        let set = RuleSet::new(Match::Any, rules.clone()).unwrap();
        assert_eq!(set.mode(), Match::Any);
        assert_eq!(set.rules(), rules);
        assert_ne!(set, RuleSet::new(Match::All, rules).unwrap());
    }
}

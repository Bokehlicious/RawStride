//! Pointer lines for folder moves (ADR 0035 §2.4).

pub fn move_to_text(name: &str) -> String {
    format!("Move to {name}")
}

pub fn changed_target_text() -> &'static str {
    "The destination folder changed."
}

pub fn no_target_text() -> &'static str {
    "No destination folder is under the pointer."
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_lines_use_the_displayed_name_and_explain_cancelled_drops() {
        assert_eq!(move_to_text("Åre 2026"), "Move to Åre 2026");
        assert_eq!(changed_target_text(), "The destination folder changed.");
        assert_eq!(
            no_target_text(),
            "No destination folder is under the pointer."
        );
    }
}

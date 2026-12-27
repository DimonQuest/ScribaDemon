use scribademon::insertion::{Destination, Editor, Field, Receipt};

struct Fake {
    field: Field,
    writes: Vec<String>,
    confirmed: bool,
}
impl Default for Fake {
    fn default() -> Self {
        Self {
            field: Field {
                identity: (1, 2, 3, 4),
                selection: (3, 5),
                length: 10,
                limit: 500,
                protected: false,
            },
            writes: vec![],
            confirmed: true,
        }
    }
}
impl Editor for Fake {
    fn focused(&self) -> Option<Field> {
        Some(self.field)
    }
    fn replace(&mut self, _: Field, text: &str) -> bool {
        self.writes.push(text.to_string());
        self.confirmed
    }
}

#[test]
fn unchanged_selection_is_replaced_once_without_enter() {
    let mut editor = Fake::default();
    let mut target = Destination::capture(&editor);
    assert_eq!(target.write(&mut editor, "hello", false), Receipt::Inserted);
    assert_eq!(target.write(&mut editor, "hello", false), Receipt::Manual);
    assert_eq!(editor.writes, ["hello"]);
}

#[test]
fn passwords_different_focus_or_changed_document_force_manual_copy() {
    for case in 0..5 {
        let mut editor = Fake::default();
        editor.field.protected = case == 0;
        let mut target = Destination::capture(&editor);
        editor.field.protected = case == 1;
        if case == 2 {
            editor.field.identity.0 = 5;
        }
        if case == 3 {
            editor.field.length = 99;
        }
        if case == 4 {
            editor.field.limit = 10;
        }
        assert_eq!(target.write(&mut editor, "hello", false), Receipt::Manual);
        assert!(editor.writes.is_empty());
    }
}

#[test]
fn confirmation_is_required_again_if_selection_changes_again() {
    let mut editor = Fake::default();
    let mut target = Destination::capture(&editor);
    editor.field.selection = (4, 5);
    assert_eq!(target.write(&mut editor, "hello", false), Receipt::Confirm);
    assert_eq!(target.write(&mut editor, "hello", false), Receipt::Confirm);
    editor.field.selection = (6, 8);
    assert_eq!(target.write(&mut editor, "hello", true), Receipt::Confirm);
    assert!(editor.writes.is_empty());
    assert_eq!(target.write(&mut editor, "hello", true), Receipt::Inserted);
}

#[test]
fn no_retry_after_uncertain_delivery() {
    let mut editor = Fake {
        confirmed: false,
        ..Fake::default()
    };
    let mut target = Destination::capture(&editor);
    assert_eq!(target.write(&mut editor, "hello", false), Receipt::Unknown);
    assert_eq!(target.write(&mut editor, "hello", true), Receipt::Manual);
    assert_eq!(editor.writes.len(), 1);
}

#[test]
fn control_characters_never_reach_the_field() {
    let mut editor = Fake::default();
    for phrase in ["", " ", "text\n", "text\r", "text\0"] {
        let mut target = Destination::capture(&editor);
        assert_eq!(target.write(&mut editor, phrase, false), Receipt::Manual);
    }
    assert!(editor.writes.is_empty());
}

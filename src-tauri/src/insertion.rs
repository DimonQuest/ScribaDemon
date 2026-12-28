#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Field {
    pub identity: (usize, usize, u32, u32),
    pub selection: (usize, usize),
    pub length: usize,
    pub limit: usize,
    pub protected: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Receipt {
    Inserted,
    Manual,
    Unknown,
    Confirm,
}

pub trait Editor {
    fn focused(&self) -> Option<Field>;
    fn replace(&mut self, field: Field, text: &str) -> bool;
}

pub struct Destination {
    field: Option<Field>,
    pending: bool,
}

impl Destination {
    pub fn capture(editor: &impl Editor) -> Self {
        Self {
            field: editor.focused(),
            pending: false,
        }
    }
    /// True when the captured control supports verified automatic insertion.
    pub fn targeted(&self) -> bool {
        self.field.is_some()
    }

    pub fn write(&mut self, editor: &mut impl Editor, text: &str, confirm: bool) -> Receipt {
        let Some(field) = self.field.take() else {
            return Receipt::Manual;
        };
        let Some(now) = editor.focused() else {
            return Receipt::Manual;
        };
        let (start, end) = now.selection;
        if field.protected
            || now.protected
            || field.identity != now.identity
            || field.length != now.length
            || start > end
            || end > now.length
            || text.trim().is_empty()
            || text.chars().any(char::is_control)
            || (now.length - (end - start)).saturating_add(text.encode_utf16().count()) > now.limit
        {
            return Receipt::Manual;
        }
        if field.selection != now.selection || (self.pending && !confirm) {
            self.pending = true;
            self.field = Some(now);
            return Receipt::Confirm;
        }
        if editor.replace(now, text) {
            Receipt::Inserted
        } else {
            Receipt::Unknown
        }
    }
}

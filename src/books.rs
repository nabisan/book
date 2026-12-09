use std::collections::BTreeMap;

use venue::InstrumentId;

use crate::book::{Book, Spec, SpecError};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Slot(pub u32);

#[derive(Clone, Debug, Default)]
pub struct Books {
    books: Vec<Book>,
    by_id: BTreeMap<InstrumentId, Slot>,
}

impl Books {
    pub fn add(&mut self, instrument: InstrumentId, spec: Spec) -> Result<Slot, SpecError> {
        if self.by_id.contains_key(&instrument) {
            return Err(SpecError::Duplicate);
        }
        let book = Book::new(instrument, spec)?;
        let slot = Slot(u32::try_from(self.books.len()).expect("fewer than 2^32 books"));
        self.books.push(book);
        self.by_id.insert(instrument, slot);
        Ok(slot)
    }

    pub fn slot(&self, instrument: &InstrumentId) -> Option<Slot> {
        self.by_id.get(instrument).copied()
    }

    pub fn get(&self, slot: Slot) -> &Book {
        &self.books[usize::try_from(slot.0).expect("u32 fits usize")]
    }

    pub fn get_mut(&mut self, slot: Slot) -> &mut Book {
        &mut self.books[usize::try_from(slot.0).expect("u32 fits usize")]
    }

    pub fn len(&self) -> usize {
        self.books.len()
    }

    pub fn is_empty(&self) -> bool {
        self.books.is_empty()
    }
}

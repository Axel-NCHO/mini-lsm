// Copyright (c) 2022-2026 Alex Chi Z
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

use anyhow::Result;

use super::StorageIterator;

enum CurrentIterator {
    A,
    B,
}

/// Merges two iterators of different types into one. If the two iterators have the same key, only
/// produce the key once and prefer the entry from A.
pub struct TwoMergeIterator<A: StorageIterator, B: StorageIterator> {
    a: A,
    b: B,
    // Add fields as need
    current: Option<CurrentIterator>,
}

impl<
    A: 'static + StorageIterator,
    B: 'static + for<'a> StorageIterator<KeyType<'a> = A::KeyType<'a>>,
> TwoMergeIterator<A, B>
{
    pub fn create(a: A, b: B) -> Result<Self> {
        Ok(Self {
            current: Self::choose_current(&a, &b),
            a,
            b,
        })
    }

    fn choose_current(a: &A, b: &B) -> Option<CurrentIterator> {
        match (a.is_valid(), b.is_valid()) {
            (false, false) => None,
            (false, true) => Some(CurrentIterator::B),
            (true, false) => Some(CurrentIterator::A),
            (true, true) => {
                if a.key() <= b.key() {
                    Some(CurrentIterator::A)
                } else {
                    Some(CurrentIterator::B)
                }
            }
        }
    }
}

impl<
    A: 'static + StorageIterator,
    B: 'static + for<'a> StorageIterator<KeyType<'a> = A::KeyType<'a>>,
> StorageIterator for TwoMergeIterator<A, B>
{
    type KeyType<'a> = A::KeyType<'a>;

    fn key(&self) -> Self::KeyType<'_> {
        match self.current {
            Some(CurrentIterator::A) | None => self.a.key(),
            Some(CurrentIterator::B) => self.b.key(),
        }
    }

    fn value(&self) -> &[u8] {
        match self.current {
            Some(CurrentIterator::A) | None => self.a.value(),
            Some(CurrentIterator::B) => self.b.value(),
        }
    }

    fn is_valid(&self) -> bool {
        self.current.is_some()
    }

    fn next(&mut self) -> Result<()> {
        match self.current {
            Some(CurrentIterator::A) => {
                while self.b.is_valid() && self.b.key() == self.a.key() {
                    self.b.next()?;
                }
                self.a.next()?;
                self.current = Self::choose_current(&self.a, &self.b);
                Ok(())
            }
            Some(CurrentIterator::B) => {
                while self.a.is_valid() && self.a.key() == self.b.key() {
                    self.a.next()?;
                }
                self.b.next()?;
                self.current = Self::choose_current(&self.a, &self.b);
                Ok(())
            }
            None => Ok(()),
        }
    }
}

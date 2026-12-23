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

#![allow(unused_variables)] // TODO(you): remove this lint after implementing this mod
#![allow(dead_code)] // TODO(you): remove this lint after implementing this mod

use std::cmp::{self};
use std::collections::BinaryHeap;
use std::collections::binary_heap::PeekMut;
use std::iter;

use anyhow::Result;

use crate::key::KeySlice;

use super::StorageIterator;

struct HeapWrapper<I: StorageIterator>(pub usize, pub Box<I>);

impl<I: StorageIterator> PartialEq for HeapWrapper<I> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == cmp::Ordering::Equal
    }
}

impl<I: StorageIterator> Eq for HeapWrapper<I> {}

impl<I: StorageIterator> PartialOrd for HeapWrapper<I> {
    fn partial_cmp(&self, other: &Self) -> Option<cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl<I: StorageIterator> Ord for HeapWrapper<I> {
    fn cmp(&self, other: &Self) -> cmp::Ordering {
        self.1
            .key()
            .cmp(&other.1.key())
            .then(self.0.cmp(&other.0))
            .reverse()
    }
}

/// Merge multiple iterators of the same type. If the same key occurs multiple times in some
/// iterators, prefer the one with smaller index.
pub struct MergeIterator<I: StorageIterator> {
    iters: BinaryHeap<HeapWrapper<I>>,
    current: Option<HeapWrapper<I>>,
}

impl<I: StorageIterator> MergeIterator<I> {
    pub fn create(iters: Vec<Box<I>>) -> Self {
        let mut heap = BinaryHeap::from_iter(
            iters
                .into_iter()
                .filter(|iter| iter.is_valid())
                .enumerate()
                .map(|(idx, i)| HeapWrapper(idx, i)),
        );
        Self {
            current: heap.pop(),
            iters: heap,
        }
    }
}

impl<I: 'static + for<'a> StorageIterator<KeyType<'a> = KeySlice<'a>>> StorageIterator
    for MergeIterator<I>
{
    type KeyType<'a> = KeySlice<'a>;

    fn key(&self) -> KeySlice<'_> {
        self.current
            .as_ref()
            .map(|wrapper| wrapper.1.key())
            .unwrap_or(KeySlice::from_slice(&[]))
    }

    fn value(&self) -> &[u8] {
        self.current
            .as_ref()
            .map(|wrapper| wrapper.1.value())
            .unwrap_or(&[])
    }

    fn is_valid(&self) -> bool {
        self.current
            .as_ref()
            .map(|wrapper| wrapper.1.is_valid())
            .unwrap_or(false)
    }

    fn next(&mut self) -> Result<()> {
        match std::mem::take(&mut self.current) {
            None => {
                self.current = self.iters.pop();
            }
            Some(mut cur) => {
                while let Some(mut next_iter) = self.iters.peek_mut()
                    && next_iter.1.key() == cur.1.key()
                {
                    if let Err(err) = next_iter.1.next() {
                        PeekMut::pop(next_iter);
                        return Err(err);
                    }
                    if !next_iter.1.is_valid() {
                        PeekMut::pop(next_iter);
                    }
                }
                cur.1.next()?;
                if cur.1.is_valid() {
                    if self.iters.peek_mut().is_some() {
                        self.iters.extend(iter::once(cur));
                        self.current = self.iters.pop();
                    } else {
                        self.current = Some(cur);
                    }
                } else {
                    self.current = self.iters.pop()
                }
            }
        };
        Ok(())
    }
}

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

use std::path::Path;
use std::sync::Arc;

use anyhow::Result;
use bytes::Bytes;

use super::{BlockMeta, SsTable};
use crate::{
    block::{Block, BlockBuilder, BlockIterator},
    key::{KeyBytes, KeySlice},
    lsm_storage::BlockCache,
    table::FileObject,
};

/// Builds an SSTable from key-value pairs.
pub struct SsTableBuilder {
    builder: BlockBuilder,
    first_key: Vec<u8>,
    last_key: Vec<u8>,
    data: Vec<u8>,
    pub(crate) meta: Vec<BlockMeta>,
    block_size: usize,
}

impl SsTableBuilder {
    /// Create a builder based on target block size.
    pub fn new(block_size: usize) -> Self {
        Self {
            builder: BlockBuilder::new(block_size),
            first_key: Vec::new(),
            last_key: Vec::new(),
            data: Vec::new(),
            meta: Vec::new(),
            block_size,
        }
    }

    /// Adds a key-value pair to SSTable.
    ///
    /// Note: You should split a new block when the current block is full.(`std::mem::replace` may
    /// be helpful here)
    pub fn add(&mut self, key: KeySlice, value: &[u8]) {
        if !self.builder.add(key, value) {
            self.new_block();
            assert!(self.builder.add(key, value));
        }
        let key_vec = key.to_key_vec().into_inner();
        if self.first_key.is_empty() {
            self.first_key = key_vec.clone();
        }
        self.last_key = key_vec;
    }

    fn new_block(&mut self) {
        let old_builder = std::mem::replace(&mut self.builder, BlockBuilder::new(self.block_size));
        let block = Arc::new(old_builder.build());
        let meta = block_meta(Arc::clone(&block), self.data.len());
        self.data.extend(block.encode());
        self.meta.push(meta);
    }

    /// Get the estimated size of the SSTable.
    ///
    /// Since the data blocks contain much more data than meta blocks, just return the size of data
    /// blocks here.
    pub fn estimated_size(&self) -> usize {
        self.data.len()
    }

    /// Builds the SSTable and writes it to the given path. Use the `FileObject` structure to manipulate the disk objects.
    pub fn build(
        mut self,
        id: usize,
        block_cache: Option<Arc<BlockCache>>,
        path: impl AsRef<Path>,
    ) -> Result<SsTable> {
        if !self.builder.is_empty() {
            self.new_block();
        }
        let mut block_meta_encoded = vec![];
        BlockMeta::encode_block_meta(&self.meta, &mut block_meta_encoded);
        let block_meta_offset = self.data.len();
        let x: Vec<u8> = self
            .data
            .iter()
            .chain(&block_meta_encoded)
            .chain(&(block_meta_offset as u32).to_le_bytes())
            .copied()
            .collect();
        let file = FileObject::create(path.as_ref(), x)?;
        SsTable::open(id, block_cache, file)
    }

    #[cfg(test)]
    pub(crate) fn build_for_test(self, path: impl AsRef<Path>) -> Result<SsTable> {
        self.build(0, None, path)
    }
}

fn block_meta(block: Arc<Block>, offset: usize) -> BlockMeta {
    let mut block_iter = BlockIterator::create_and_seek_to_first(Arc::clone(&block));
    let first_key: KeyBytes =
        KeyBytes::from_bytes(Bytes::copy_from_slice(block_iter.key().into_inner()));
    block_iter.seek_to(block.offsets.len() - 1);
    let last_key: KeyBytes =
        KeyBytes::from_bytes(Bytes::copy_from_slice(block_iter.key().into_inner()));
    BlockMeta {
        offset,
        first_key,
        last_key,
    }
}

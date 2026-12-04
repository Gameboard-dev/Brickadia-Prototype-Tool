//! Where the card keeps the bricks: blocks of a million bricks each, in
//! buffers the processor writes and the card reads where they stand
//! (`Gpu::mapped_buffer`), a tile's bricks of one look a run of one block.
//!
//! A tile given again frees its runs and takes new ones, so a block is
//! a list of free runs, first fit, joined with their neighbours when
//! freed. Blocks and not one buffer: a buffer cannot grow in place, and
//! copying 50 MB of bricks into a larger one when the lawn grows would be
//! the 269 ms first fill that step 0 measured all over again; a new block
//! is made when none has room. A million bricks (32 MB) is the large
//! lawn's two thirds, so most workspaces have one block, and the largest
//! measured (1.95 million bricks) two.

use super::gpu::{Buffer, Gpu};
use ash::vk;

/// One brick as the card reads it: 32 bytes (see shaders/common.glsl).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brick {
    pub at: [f32; 3],
    pub colour: u32,
    pub size: [f32; 3],
    pub faces: u32,
}

/// Bricks a block holds.
pub const BLOCK: u32 = 1 << 20;

pub struct Block {
    pub buffer: Buffer,
    pub set: vk::DescriptorSet,
    /// the runs not in use: where each starts and how long it is, in order
    free: Vec<(u32, u32)>,
}

/// A run of bricks in a block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    pub block: u32,
    pub first: u32,
    pub count: u32,
}

#[derive(Default)]
pub struct Store {
    pub blocks: Vec<Block>,
}

impl Store {
    /// Write `bricks` into a run of their own, making a block if none has room
    /// (`make` makes one: a buffer of `BLOCK` bricks and its descriptor set).
    pub fn put(&mut self, gpu: &Gpu, bricks: &[Brick], make: impl FnOnce(&Gpu) -> Result<Block, String>) -> Result<Run, String> {
        let count = bricks.len() as u32;
        if count == 0 || count > BLOCK {
            return Err(format!("a run of {count} bricks"));
        }
        let found = self.blocks.iter().enumerate().find_map(|(b, block)| block.free.iter().position(|&(_, length)| length >= count).map(|n| (b, n)));
        let (block, n) = match found {
            Some(found) => found,
            None => {
                self.blocks.push(make(gpu)?);
                (self.blocks.len() - 1, 0)
            }
        };
        let free = &mut self.blocks[block].free;
        let (first, length) = free[n];
        if length == count {
            free.remove(n);
        } else {
            free[n] = (first + count, length - count);
        }
        let buffer = &self.blocks[block].buffer;
        // (written where the card reads it: no copy after, see `Gpu::mapped_buffer`)
        unsafe { std::ptr::copy_nonoverlapping(bricks.as_ptr(), (buffer.mapped as *mut Brick).add(first as usize), bricks.len()) };
        Ok(Run { block: block as u32, first, count })
    }

    /// Give a run back. The card must be done with it (see `Vulkan::settle`).
    pub fn free(&mut self, run: Run) {
        let free = &mut self.blocks[run.block as usize].free;
        let at = free.partition_point(|&(first, _)| first < run.first);
        free.insert(at, (run.first, run.count));
        // (joined with the run after it, then with the one before)
        if at + 1 < free.len() && free[at].0 + free[at].1 == free[at + 1].0 {
            free[at].1 += free[at + 1].1;
            free.remove(at + 1);
        }
        if at > 0 && free[at - 1].0 + free[at - 1].1 == free[at].0 {
            free[at - 1].1 += free[at].1;
            free.remove(at);
        }
    }
}

impl Block {
    pub fn new(buffer: Buffer, set: vk::DescriptorSet) -> Block {
        Block { buffer, set, free: vec![(0, BLOCK)] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freed_runs_join_their_neighbours() {
        let mut block = Block { buffer: Buffer { buffer: vk::Buffer::null(), memory: vk::DeviceMemory::null(), mapped: std::ptr::null_mut(), size: 0 }, set: vk::DescriptorSet::null(), free: vec![(30, BLOCK - 30)] };
        let mut store = Store { blocks: Vec::new() };
        block.free = vec![(30, BLOCK - 30)];
        store.blocks.push(block);
        // three runs of ten taken from the start, freed in the order middle, first, last: one run again
        for first in [10, 0, 20] {
            store.free(Run { block: 0, first, count: 10 });
        }
        assert_eq!(store.blocks[0].free, vec![(0, BLOCK)]);
        std::mem::forget(store);
    }
}

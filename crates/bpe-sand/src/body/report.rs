//! What the card reports at the end of each frame ([`Report`]), read back two frames later without
//! waiting (Water's way, `bpe-water/src/drops/clock.rs`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The words of the counts' head the report copies.
pub(crate) const REPORT_WORDS: usize = 16;
/// Reports on their way back at once.
const SLOTS: usize = 3;

/// The card's report of a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Report {
    /// The frame it reports (frames played before it ended, so the first frame's is 1).
    pub frame: u32,
    /// Grains in the course at the frame's end.
    pub alive: u32,
    /// Of them, awake.
    pub awake: u32,
    /// The fastest grain's speed in the frame, pixels a second.
    pub fastest: f32,
    /// Sideways springs not kept in the frame (a grain touching more than `HISTORY`).
    pub overflow: u32,
    /// Births dropped since the start (they would have overlapped a grain or a solid, or the body
    /// was full).
    pub dropped: u32,
    /// Grains that left the course since the start.
    pub left: u32,
    /// Whether the body holds the most grains it may.
    pub full: bool,
    /// Grains born since the start (the gone included).
    pub count: u32,
}

impl Report {
    pub(crate) fn from_words(frame: u32, w: &[u32]) -> Report {
        let fastest = f32::from_bits(w[9]);
        Report {
            frame,
            alive: w[13],
            awake: w[12],
            fastest: if fastest.is_finite() { fastest } else { 0.0 },
            overflow: w[8],
            dropped: w[7],
            left: w[6],
            full: w[10] != 0,
            count: w[5],
        }
    }
}

struct Slot {
    buffer: wgpu::Buffer,
    pending: Option<(u32, wgpu::SubmissionIndex)>,
    mapped: Arc<AtomicBool>,
}

/// The report slots and the latest report read.
pub(crate) struct Clock {
    slots: Vec<Slot>,
    pub(crate) latest: Report,
}

impl Clock {
    pub(crate) fn new(device: &wgpu::Device) -> Clock {
        let slots = (0..SLOTS)
            .map(|_| Slot {
                buffer: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("sand report"),
                    size: (REPORT_WORDS * 4) as u64,
                    usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
                pending: None,
                mapped: Arc::new(AtomicBool::new(false)),
            })
            .collect();
        Clock { slots, latest: Report::default() }
    }

    /// The slot frame `frame`'s report goes to: one free (a report still on its way there is waited
    /// for and read first).
    pub(crate) fn slot_for(&mut self, device: &wgpu::Device, frame: u32) -> &wgpu::Buffer {
        let k = frame as usize % SLOTS;
        if self.slots[k].pending.is_some() {
            self.read_slot(device, k, true);
        }
        &self.slots[k].buffer
    }

    /// Marks frame `frame`'s report as sent in `done`, and asks for it.
    pub(crate) fn sent(&mut self, frame: u32, done: wgpu::SubmissionIndex) {
        let k = frame as usize % SLOTS;
        let slot = &mut self.slots[k];
        slot.mapped.store(false, Ordering::SeqCst);
        let flag = slot.mapped.clone();
        slot.buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            if r.is_ok() {
                flag.store(true, Ordering::SeqCst);
            }
        });
        slot.pending = Some((frame, done));
    }

    /// Reads every report back already (waiting for none unless `wait`).
    pub(crate) fn collect(&mut self, device: &wgpu::Device, wait: bool) {
        let _ = device.poll(wgpu::PollType::Poll);
        let mut order: Vec<usize> = (0..SLOTS).filter(|&k| self.slots[k].pending.is_some()).collect();
        order.sort_by_key(|&k| self.slots[k].pending.as_ref().map(|p| p.0));
        for k in order {
            self.read_slot(device, k, wait);
        }
    }

    fn read_slot(&mut self, device: &wgpu::Device, k: usize, wait: bool) {
        let Some((frame, done)) = self.slots[k].pending.clone() else { return };
        if !self.slots[k].mapped.load(Ordering::SeqCst) {
            if !wait {
                return;
            }
            let _ = device.poll(wgpu::PollType::Wait { submission_index: Some(done), timeout: None });
            while !self.slots[k].mapped.load(Ordering::SeqCst) {
                let _ = device.poll(wgpu::PollType::wait_indefinitely());
            }
        }
        let slot = &mut self.slots[k];
        let words: Vec<u32> = {
            let mapped = slot.buffer.slice(..).get_mapped_range().expect("the report is mapped");
            bytemuck::pod_collect_to_vec(&mapped[..])
        };
        slot.buffer.unmap();
        slot.pending = None;
        if frame >= self.latest.frame {
            self.latest = Report::from_words(frame, &words);
        }
    }
}
